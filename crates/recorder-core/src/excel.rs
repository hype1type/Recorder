//! Excel（.xlsx）导出：记录汇总 + 送测明细两个工作表。
//!
//! 纯 Rust 生成 OOXML（zip + XML），不依赖 Office / Excel COM，也不引入新依赖。
//! 导出的工作簿包含：
//! - `记录汇总`：一条记录一行，包含项目/件号/测试/进度/报告/完成情况/送测统计等字段；
//! - `送测明细`：一条送测记录一行，包含实验室/需求/日期/完成/取回/结果/问题/邮件等字段。

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use crate::errors::CoreError;
use crate::model::Record;
use crate::rules;

const SUMMARY_HEADERS: &[&str] = &[
    "序号",
    "项目",
    "件号",
    "样品类型",
    "测试名称",
    "登记日期",
    "项目号",
    "状态",
    "失效说明",
    "拍照",
    "送测",
    "报告",
    "报告日期",
    "完成日期",
    "完成来源",
    "记录分类",
    "送测次数",
    "待完成送测",
    "异常送测",
    "手动完成",
];

const SUMMARY_WIDTHS: &[f64] = &[
    6.0, 10.0, 18.0, 12.0, 18.0, 12.0, 16.0, 9.0, 28.0, 7.0, 7.0, 7.0, 12.0, 12.0, 11.0, 10.0,
    9.0, 11.0, 10.0, 10.0,
];

const SUMMARY_CENTER: &[bool] = &[
    true, false, false, true, false, true, false, true, false, true, true, true, true, true,
    true, true, true, true, true, true,
];

const LAB_HEADERS: &[&str] = &[
    "序号",
    "项目",
    "件号",
    "样品类型",
    "测试名称",
    "记录分类",
    "实验室",
    "检测需求",
    "送测日期",
    "送测时间",
    "是否完成",
    "完成日期",
    "是否取回",
    "检测结果",
    "问题描述",
    "邮件文件",
];

const LAB_WIDTHS: &[f64] = &[
    6.0, 10.0, 18.0, 12.0, 18.0, 10.0, 12.0, 32.0, 12.0, 10.0, 9.0, 12.0, 9.0, 10.0, 28.0,
    36.0,
];

const LAB_CENTER: &[bool] = &[
    true, false, false, true, false, true, false, false, true, true, true, true, true, true,
    false, false,
];

fn xml_escape(value: &str) -> String {
    // 统一换行，并去掉 XML 1.0 不允许的控制字符（保留 \n 与 \t）
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len() + 8);
    for c in normalized.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\n' | '\t' => out.push(c),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

/// 1 基列号 → Excel 列字母（1=A, 26=Z, 27=AA）。
fn col_name(mut idx: usize) -> String {
    let mut chars = Vec::new();
    while idx > 0 {
        let rem = (idx - 1) % 26;
        chars.push((b'A' + rem as u8) as char);
        idx = (idx - 1) / 26;
    }
    chars.iter().rev().collect()
}

fn inline_cell(row: usize, col: usize, value: &str, style: u8) -> String {
    format!(
        "<c r=\"{}{}\" s=\"{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
        col_name(col),
        row,
        style,
        xml_escape(value)
    )
}

fn display_width(text: &str) -> usize {
    text.chars()
        .map(|c| if (c as u32) >= 0x2E80 { 2 } else { 1 })
        .sum()
}

/// 估算单元格在列宽下折行后的行数，用于设置合适的行高。
fn wrapped_lines(text: &str, width_chars: usize) -> usize {
    let usable = width_chars.max(4).saturating_sub(1);
    text.split('\n')
        .map(|line| {
            let w = display_width(line);
            if w == 0 {
                1
            } else {
                (w + usable - 1) / usable
            }
        })
        .sum()
}

fn yes_no(v: bool) -> &'static str {
    if v {
        "是"
    } else {
        "否"
    }
}

fn result_text(result: &str) -> &'static str {
    match result {
        "normal" => "正常",
        "abnormal" => "异常",
        _ => "",
    }
}

fn completion_source_text(source: &str) -> &'static str {
    match source {
        "report" => "报告日期",
        "lab" => "送测完成",
        _ => "",
    }
}

/// 把记录转换成 `记录汇总` 工作表的数据行（不含表头）。
pub fn summary_rows(records: &[Record]) -> Vec<Vec<String>> {
    records
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (completion_date, completion_source) = rules::completion_info(r);
            let total = r.lab_records.len();
            let pending = r.lab_records.iter().filter(|l| !l.is_done()).count();
            let abnormal = r
                .lab_records
                .iter()
                .filter(|l| l.is_done() && l.result_str() == "abnormal")
                .count();
            vec![
                (i + 1).to_string(),
                r.project.clone(),
                r.part_no.clone(),
                r.sample_type.clone(),
                r.test_name.clone(),
                r.date.clone(),
                r.project_no.clone(),
                r.status.clone(),
                r.failure_note.clone().unwrap_or_default(),
                yes_no(r.photo).to_string(),
                yes_no(r.send).to_string(),
                yes_no(r.report).to_string(),
                r.report_date.clone().unwrap_or_default(),
                completion_date,
                completion_source_text(completion_source).to_string(),
                r.category.clone(),
                total.to_string(),
                pending.to_string(),
                abnormal.to_string(),
                yes_no(matches!(r.manually_completed, Some(true))).to_string(),
            ]
        })
        .collect()
}

/// 把记录中的送测记录展开成 `送测明细` 工作表的数据行（不含表头）。
pub fn lab_detail_rows(records: &[Record]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut seq = 0usize;
    for r in records {
        for lab in &r.lab_records {
            seq += 1;
            rows.push(vec![
                seq.to_string(),
                r.project.clone(),
                r.part_no.clone(),
                r.sample_type.clone(),
                r.test_name.clone(),
                r.category.clone(),
                lab.lab_name.clone(),
                lab.requirement.clone(),
                lab.date.clone(),
                lab.time.clone(),
                yes_no(lab.is_done()).to_string(),
                lab.done_date.clone().unwrap_or_default(),
                yes_no(lab.is_retrieved()).to_string(),
                result_text(lab.result_str()).to_string(),
                lab.problem.clone().unwrap_or_default(),
                lab.msg_path.clone().unwrap_or_default(),
            ]);
        }
    }
    rows
}

fn build_sheet_xml(
    headers: &[&str],
    rows: &[Vec<String>],
    widths: &[f64],
    center: &[bool],
) -> String {
    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>");
    xml.push_str("<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">");
    xml.push_str("<sheetViews><sheetView workbookViewId=\"0\">");
    xml.push_str("<pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/>");
    xml.push_str("</sheetView></sheetViews>");
    xml.push_str("<sheetFormatPr defaultRowHeight=\"18\"/>");

    xml.push_str("<cols>");
    for (i, width) in widths.iter().enumerate() {
        let idx = i + 1;
        xml.push_str(&format!(
            "<col min=\"{}\" max=\"{}\" width=\"{:.0}\" customWidth=\"1\"/>",
            idx, idx, width
        ));
    }
    xml.push_str("</cols>");

    xml.push_str("<sheetData>");
    xml.push_str("<row r=\"1\" ht=\"26\" customHeight=\"1\">");
    for (i, header) in headers.iter().enumerate() {
        xml.push_str(&inline_cell(1, i + 1, header, 1));
    }
    xml.push_str("</row>");

    for (ri, row) in rows.iter().enumerate() {
        let row_num = ri + 2;
        let lines = row
            .iter()
            .enumerate()
            .map(|(ci, value)| {
                let width = widths.get(ci).copied().unwrap_or(12.0).round() as usize;
                wrapped_lines(value, width)
            })
            .max()
            .unwrap_or(1)
            .max(1);
        let height = (lines * 15 + 6).clamp(20, 180);
        xml.push_str(&format!(
            "<row r=\"{}\" ht=\"{}\" customHeight=\"1\">",
            row_num, height
        ));
        for (ci, value) in row.iter().enumerate() {
            let style = if center.get(ci).copied().unwrap_or(false) {
                3
            } else {
                2
            };
            xml.push_str(&inline_cell(row_num, ci + 1, value, style));
        }
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData>");

    xml.push_str(&format!(
        "<autoFilter ref=\"A1:{}{}\"/>",
        col_name(widths.len()),
        rows.len() + 1
    ));
    xml.push_str(
        "<pageMargins left=\"0.4\" right=\"0.4\" top=\"0.5\" bottom=\"0.5\" header=\"0.2\" footer=\"0.2\"/>",
    );
    xml.push_str("</worksheet>");
    xml
}

fn content_types_xml() -> &'static str {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#
}

fn root_rels_xml() -> &'static str {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
}

fn workbook_xml() -> &'static str {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><bookViews><workbookView xWindow="0" yWindow="0" windowWidth="24000" windowHeight="12000"/></bookViews><sheets><sheet name="记录汇总" sheetId="1" r:id="rId1"/><sheet name="送测明细" sheetId="2" r:id="rId2"/></sheets></workbook>"#
}

fn workbook_rels_xml() -> &'static str {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#
}

fn styles_xml() -> &'static str {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="3"><font><sz val="11"/><color rgb="FF1F2937"/><name val="等线"/><family val="2"/></font><font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="等线"/><family val="2"/></font><font><b/><sz val="11"/><color rgb="FF1F2937"/><name val="等线"/><family val="2"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF4A69BD"/><bgColor indexed="64"/></patternFill></fill></fills><borders count="2"><border><left/><right/><top/><bottom/><diagonal/></border><border><left style="thin"><color rgb="FFD6DEE8"/></left><right style="thin"><color rgb="FFD6DEE8"/></right><top style="thin"><color rgb="FFD6DEE8"/></top><bottom style="thin"><color rgb="FFD6DEE8"/></bottom><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="5"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf><xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyFont="1" applyBorder="1" applyAlignment="1"><alignment vertical="top" wrapText="1"/></xf><xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="top" wrapText="1"/></xf><xf numFmtId="0" fontId="2" fillId="0" borderId="1" xfId="0" applyFont="1" applyBorder="1" applyAlignment="1"><alignment vertical="top" wrapText="1"/></xf></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles><dxfs count="0"/><tableStyles count="0" defaultTableStyle="TableStyleMedium2" defaultPivotStyle="PivotStyleLight16"/></styleSheet>"#
}

/// 生成 xlsx 文件字节（内存中，不落盘）。
pub fn build_xlsx_bytes(records: &[Record]) -> Result<Vec<u8>, CoreError> {
    let summary = build_sheet_xml(
        SUMMARY_HEADERS,
        &summary_rows(records),
        SUMMARY_WIDTHS,
        SUMMARY_CENTER,
    );
    let labs = build_sheet_xml(LAB_HEADERS, &lab_detail_rows(records), LAB_WIDTHS, LAB_CENTER);

    let entries: Vec<(&str, String)> = vec![
        ("[Content_Types].xml", content_types_xml().to_string()),
        ("_rels/.rels", root_rels_xml().to_string()),
        ("xl/workbook.xml", workbook_xml().to_string()),
        ("xl/_rels/workbook.xml.rels", workbook_rels_xml().to_string()),
        ("xl/styles.xml", styles_xml().to_string()),
        ("xl/worksheets/sheet1.xml", summary),
        ("xl/worksheets/sheet2.xml", labs),
    ];

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, content) in entries {
            zip.start_file(name, options)
                .map_err(|e| CoreError::Io(format!("生成 Excel 失败（{}）：{}", name, e)))?;
            zip.write_all(content.as_bytes())
                .map_err(|e| CoreError::Io(format!("写入 Excel 条目失败（{}）：{}", name, e)))?;
        }
        zip.finish()
            .map_err(|e| CoreError::Io(format!("生成 Excel 文件失败：{}", e)))?;
    }
    Ok(cursor.into_inner())
}

/// 导出记录到 `.xlsx` 文件；若路径没有 `.xlsx` 后缀会自动补上，返回最终路径。
pub fn export_records_excel(out_path: &Path, records: &[Record]) -> Result<PathBuf, CoreError> {
    let mut out = out_path.to_path_buf();
    let has_xlsx = out
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("xlsx"))
        .unwrap_or(false);
    if !has_xlsx {
        if out.extension().is_some() {
            out.set_extension("xlsx");
        } else {
            let name = out
                .file_name()
                .map(|n| format!("{}.xlsx", n.to_string_lossy()))
                .unwrap_or_else(|| "工作记录.xlsx".to_string());
            out.set_file_name(name);
        }
    }
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CoreError::Io(format!("创建导出目录失败：{}", e)))?;
        }
    }
    let bytes = build_xlsx_bytes(records)?;
    std::fs::write(&out, bytes)
        .map_err(|e| CoreError::Io(format!("写入 Excel 文件失败：{}", e)))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LabRecord;

    fn sample_record() -> Record {
        Record {
            project: "P600".into(),
            part_no: "SN<01>&A".into(),
            sample_type: "内部".into(),
            test_name: "静扭".into(),
            date: "2026-01-02".into(),
            project_no: "PN-001".into(),
            status: "失效".into(),
            failure_note: Some("齿面剥落\n需复查".into()),
            photo: true,
            send: true,
            report: true,
            report_date: Some("2026-01-10".into()),
            category: "已完成".into(),
            manually_completed: None,
            id: "r1".into(),
            display_name: "P600_内部_静扭".into(),
            extra: Default::default(),
            lab_records: vec![
                LabRecord {
                    lab_name: "材料实验室".into(),
                    requirement: "做硬度测试 & 金相".into(),
                    date: "2026-01-03".into(),
                    time: "10:30".into(),
                    done: Some(true),
                    done_date: Some("2026-01-05".into()),
                    retrieved: Some(true),
                    result: Some("abnormal".into()),
                    problem: Some("硬度偏低".into()),
                    msg_path: Some("C:\\mail\\a.msg".into()),
                    ..Default::default()
                },
                LabRecord {
                    lab_name: "油品实验室".into(),
                    requirement: "检测粘度".into(),
                    date: "2026-01-04".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn builds_valid_xlsx_with_two_sheets() {
        let rec = sample_record();
        let bytes = build_xlsx_bytes(&[rec]).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        for name in [
            "[Content_Types].xml",
            "_rels/.rels",
            "xl/workbook.xml",
            "xl/_rels/workbook.xml.rels",
            "xl/styles.xml",
            "xl/worksheets/sheet1.xml",
            "xl/worksheets/sheet2.xml",
        ] {
            assert!(archive.by_name(name).is_ok(), "missing {name}");
        }
        let mut sheet1 = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(), &mut sheet1)
            .unwrap();
        assert!(sheet1.contains("项目"));
        assert!(sheet1.contains("SN&lt;01&gt;&amp;A"));
        assert!(sheet1.contains("异常送测"));
        assert!(sheet1.contains("报告日期"));

        let mut sheet2 = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("xl/worksheets/sheet2.xml").unwrap(), &mut sheet2)
            .unwrap();
        assert!(sheet2.contains("材料实验室"));
        assert!(sheet2.contains("做硬度测试 &amp; 金相"));
        assert!(sheet2.contains("异常"));
        assert!(sheet2.contains("硬度偏低"));
        assert!(sheet2.contains("油品实验室"));

        roxmltree::Document::parse(&sheet1).unwrap();
        roxmltree::Document::parse(&sheet2).unwrap();
    }

    #[test]
    fn summary_and_detail_rows_match_fields() {
        let rec = sample_record();
        let summary = summary_rows(&[rec.clone()]);
        assert_eq!(summary.len(), 1);
        let row = &summary[0];
        assert_eq!(row[0], "1");
        assert_eq!(row[1], "P600");
        assert_eq!(row[7], "失效");
        assert_eq!(row[10], "是");
        assert_eq!(row[13], "2026-01-10");
        assert_eq!(row[14], "报告日期");
        assert_eq!(row[16], "2");
        assert_eq!(row[17], "1");
        assert_eq!(row[18], "1");
        assert_eq!(row[19], "否");

        let details = lab_detail_rows(&[rec]);
        assert_eq!(details.len(), 2);
        assert_eq!(details[0][6], "材料实验室");
        assert_eq!(details[0][13], "异常");
        assert_eq!(details[1][10], "否");
    }

    #[test]
    fn writes_file_and_appends_xlsx_extension() {
        let tmp = tempfile::tempdir().unwrap();
        let out = export_records_excel(&tmp.path().join("工作记录"), &[]).unwrap();
        assert_eq!(out.extension().unwrap(), "xlsx");
        assert!(out.is_file());
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
        assert!(archive.by_name("xl/worksheets/sheet1.xml").is_ok());
    }

    #[test]
    fn col_names_work_for_multi_letters() {
        assert_eq!(col_name(1), "A");
        assert_eq!(col_name(26), "Z");
        assert_eq!(col_name(27), "AA");
        assert_eq!(col_name(52), "AZ");
    }
}