//! Word 申请单（.docx）填充：纯 Rust 实现，不依赖 Office / python-docx。
//!
//! 模板版式与 Python 原版 `WordRequestDialog.export_word` 完全一致：
//! - 第 1 行第 2 个 `<w:sdt>` 内容控件里的 `<w:tc>` ← 报告形式
//! - rows[2].cells[4] ← 项目号
//! - rows[5].cells[4] ← 背景信息和其他信息
//! - rows[9+offset] 的 cells[1,6,7,9] ← 样品名称/数量/材料/样品状态
//! - rows[17+offset] 的 cells[0,8,10,15] ← 试验项目/序号/评价标准/附加条件
//! - rows[25].cells[2] ← 期望完成日期（Y.M.D）
//! - rows[27].cells[12] ← 收样日期（Y.M.D）
//!
//! 单元格索引按"网格列"计算（考虑 `w:gridSpan` 横向合并，与 python-docx `row.cells` 一致）。
//! 写入时保留段落里的 `permStart/permEnd` 等非 run 元素，仅移除直接子 `<w:r>` 再追加新 run；
//! 中文用宋体十号、英文数字用 Arial 十号。

use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use roxmltree::{Document, Node};

use crate::errors::CoreError;
use crate::model::{WordRequestData, WORD_MAX_SAMPLES};

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn is_w(n: &Node, name: &str) -> bool {
    n.is_element()
        && n.tag_name().name() == name
        && n.tag_name().namespace() == Some(W_NS)
}

fn child_elements<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Vec<Node<'a, 'i>> {
    n.children().filter(|c| is_w(c, name)).collect()
}

/// 把一行展开成"网格列"→tc 节点（处理 gridSpan 横向合并，近似 python-docx `row.cells`）。
fn row_grid_cells<'a, 'i>(row: Node<'a, 'i>) -> Vec<Node<'a, 'i>> {
    let mut cells = Vec::new();
    for tc in child_elements(row, "tc") {
        let mut span = 1usize;
        for tc_pr in child_elements(tc, "tcPr") {
            for gs in child_elements(tc_pr, "gridSpan") {
                if let Some(v) = gs.attribute((W_NS, "val")).and_then(|s| s.parse::<usize>().ok()) {
                    span = v.clamp(1, 64);
                }
            }
        }
        for _ in 0..span {
            cells.push(tc);
        }
    }
    cells
}

/// 文本按中英文切分：CJK 字符用宋体，其余用 Arial（对应 Python 的 `[\\u3400-\\u9fff]+` 切分）。
fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x9FFF)
}

fn run_xml(text: &str, font: &str) -> String {
    format!(
        "<w:r><w:rPr><w:rFonts w:ascii=\"{f}\" w:hAnsi=\"{f}\" w:eastAsia=\"宋体\"/><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/></w:rPr><w:t xml:space=\"preserve\">{t}</w:t></w:r>",
        f = font,
        t = xml_escape(text)
    )
}

/// 生成单元格文本对应的若干 run：中文→宋体十号，英文数字→Arial 十号。
pub fn build_runs_xml(text: &str) -> String {
    let mut out = String::new();
    let mut seg = String::new();
    let mut seg_cjk: Option<bool> = None;
    let flush = |out: &mut String, seg: &mut String, cjk: bool| {
        if seg.is_empty() {
            return;
        }
        out.push_str(&run_xml(seg, if cjk { "宋体" } else { "Arial" }));
        seg.clear();
    };
    for c in text.chars() {
        let cjk = is_cjk(c);
        if let Some(prev) = seg_cjk {
            if prev != cjk {
                flush(&mut out, &mut seg, prev);
            }
        }
        seg_cjk = Some(cjk);
        seg.push(c);
    }
    if let Some(prev) = seg_cjk {
        flush(&mut out, &mut seg, prev);
    }
    out
}

/// 找出 tc 的第一个直接子段落。
fn first_paragraph<'a, 'i>(tc: Node<'a, 'i>) -> Option<Node<'a, 'i>> {
    tc.children().find(|c| is_w(c, "p"))
}

/// 对一个段落元素生成替换后的完整段落 XML（移除直接子 run，保留其他子元素并追加新 run）。
fn rewrite_paragraph(raw: &str, p: Node, runs_xml: &str) -> String {
    let trimmed_end = raw.trim_end();
    if trimmed_end.ends_with("/>") {
        // 自闭合 <w:p .../>：展开为 <w:p ...>runs</w:p>，保留原有属性
        let open = &trimmed_end[..trimmed_end.len() - 2];
        return format!("{}>{}</w:p>", open, runs_xml);
    }
    // 计算直接子 run 在 raw 中的相对范围（raw 即 p 元素的完整切片）
    let base = p.range().start;
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for c in p.children() {
        if is_w(&c, "r") {
            ranges.push((c.range().start - base, c.range().end - base));
        }
    }
    let mut content = raw.to_string();
    // 直接子 run 互不重叠；从后往前删时前面的偏移保持不变
    ranges.sort_by(|a, b| b.0.cmp(&a.0));
    for (s, e) in ranges {
        if s <= e && e <= content.len() {
            content.replace_range(s..e, "");
        }
    }
    // 在结束标签 </w:p> 前插入 runs
    let close_idx = content.rfind("</").unwrap_or(content.len());
    format!("{}{}{}", &content[..close_idx], runs_xml, &content[close_idx..])
}

/// 应用一个单元格写入操作：(p 元素范围, 新段落 XML) 收集后统一替换。
struct Edit {
    start: usize,
    end: usize,
    new_xml: String,
}

fn collect_edits(xml: &str, targets: &[(Node, String)]) -> Result<Vec<Edit>, CoreError> {
    let mut edits: Vec<Edit> = Vec::new();
    let mut seen_para_starts: Vec<usize> = Vec::new();
    for (tc, text) in targets {
        let Some(p) = first_paragraph(*tc) else {
            continue;
        };
        let range = p.range();
        if seen_para_starts.contains(&range.start) {
            continue;
        }
        seen_para_starts.push(range.start);
        let raw = xml
            .get(range.start..range.end)
            .ok_or_else(|| CoreError::Template("段落范围越界".into()))?;
        let runs = build_runs_xml(text);
        let new_xml = rewrite_paragraph(raw, p, &runs);
        edits.push(Edit {
            start: range.start,
            end: range.end,
            new_xml,
        });
    }
    edits.sort_by(|a, b| b.start.cmp(&a.start)); // 从后往前替换
    Ok(edits)
}

/// 根据模板版式，把 `data` 填入 `word/document.xml` 文本，返回新的 document.xml。
pub fn fill_document_xml(xml: &str, data: &WordRequestData) -> Result<String, CoreError> {
    let edits = {
        let doc = Document::parse(xml)
            .map_err(|e| CoreError::Template(format!("模板 document.xml 解析失败：{}", e)))?;
        let table = doc
            .descendants()
            .find(|n| is_w(n, "tbl"))
            .ok_or_else(|| CoreError::Template("模板中没有表格".into()))?;
        let rows = child_elements(table, "tr");
        let need_rows = [
            1usize,
            2,
            5,
            9 + WORD_MAX_SAMPLES - 1,
            17 + WORD_MAX_SAMPLES - 1,
            25,
            27,
        ];
        let max_row = *need_rows.iter().max().unwrap_or(&27);
        if rows.len() <= max_row {
            return Err(CoreError::Template(format!(
                "模板表格行数不足（需要至少 {} 行，实际 {} 行）",
                max_row + 1,
                rows.len()
            )));
        }
        let cell_at = |row_idx: usize, col_idx: usize| -> Result<Node, CoreError> {
            let cells = row_grid_cells(rows[row_idx]);
            cells.get(col_idx).copied().ok_or_else(|| {
                CoreError::Template(format!(
                    "模板第 {} 行缺少第 {} 列（实际 {} 列）",
                    row_idx + 1,
                    col_idx + 1,
                    cells.len()
                ))
            })
        };
        let mut targets: Vec<(Node, String)> = Vec::new();

        // 报告形式：rows[1] 里第 2 个 sdt 内的第一个 tc
        {
            let sdts: Vec<Node> = rows[1].descendants().filter(|n| is_w(n, "sdt")).collect();
            if sdts.len() >= 2 {
                if let Some(tc) = sdts[1].descendants().find(|n| is_w(n, "tc")) {
                    targets.push((tc, data.report_type.clone()));
                }
            }
        }
        targets.push((cell_at(2, 4)?, data.project_no.trim().to_string()));
        targets.push((cell_at(5, 4)?, data.background.trim().to_string()));

        for offset in 0..WORD_MAX_SAMPLES {
            let sample_row = 9 + offset;
            let test_row = 17 + offset;
            if let Some(s) = data.samples.get(offset) {
                targets.push((cell_at(sample_row, 1)?, s.sample_name.trim().to_string()));
                targets.push((cell_at(sample_row, 6)?, s.quantity.trim().to_string()));
                targets.push((cell_at(sample_row, 7)?, non_empty_or_slash(&s.material)));
                targets.push((cell_at(sample_row, 9)?, non_empty_or_slash(&s.condition)));
                targets.push((cell_at(test_row, 0)?, s.test_item.trim().to_string()));
                targets.push((cell_at(test_row, 8)?, (offset + 1).to_string()));
                targets.push((cell_at(test_row, 10)?, non_empty_or_slash(&s.criterion)));
                targets.push((cell_at(test_row, 15)?, non_empty_or_slash(&s.additional)));
            } else {
                targets.push((cell_at(sample_row, 1)?, String::new()));
                targets.push((cell_at(sample_row, 6)?, String::new()));
                targets.push((cell_at(sample_row, 7)?, String::new()));
                targets.push((cell_at(sample_row, 9)?, String::new()));
                targets.push((cell_at(test_row, 0)?, String::new()));
                targets.push((cell_at(test_row, 8)?, String::new()));
                targets.push((cell_at(test_row, 10)?, String::new()));
                targets.push((cell_at(test_row, 15)?, String::new()));
            }
        }
        targets.push((cell_at(25, 2)?, word_date(&data.expected_date)));
        targets.push((cell_at(27, 12)?, word_date(&data.receive_date)));

        collect_edits(xml, &targets)?
    };
    let mut out = xml.to_string();
    for e in edits {
        if e.end <= out.len() && e.start <= e.end {
            out.replace_range(e.start..e.end, &e.new_xml);
        }
    }
    Ok(out)
}

fn non_empty_or_slash(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() {
        "/".to_string()
    } else {
        t.to_string()
    }
}

/// `YYYY-MM-DD` → `Y.M.D`（不补零，对应 Python `_word_date`）。
pub fn word_date(date_str: &str) -> String {
    use chrono::Datelike;
    match crate::model::parse_date(date_str) {
        Some(d) => format!("{}.{}.{}", d.year(), d.month(), d.day()),
        None => date_str.to_string(),
    }
}

/// 默认导出文件名（对应 Python `export_word` 中的 default_name 逻辑）。
pub fn default_filename(is_oil: bool, project: &str, first_test_item: &str, receive_date: &str) -> String {
    let raw = if is_oil {
        format!(
            "RF_OC_15704-5_E_化学实验室测试申请单_{}_{}_{}.docx",
            project,
            if first_test_item.is_empty() { "油品分析" } else { first_test_item },
            receive_date
        )
    } else {
        format!(
            "RF_OC_15704-4_F_物理实验室测试申请单_{}_{}_{}.docx",
            project, first_test_item, receive_date
        )
    };
    raw.chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            _ => c,
        })
        .collect()
}

/// 填充模板并写出到 `out_path`（读取模板 zip → 替换 word/document.xml → 写出新 zip）。
pub fn fill_docx(template: &Path, out_path: &Path, data: &WordRequestData) -> Result<(), CoreError> {
    let template_bytes = fs::read(template)
        .map_err(|e| CoreError::Template(format!("无法读取模板 {}：{}", template.display(), e)))?;
    let filled = fill_docx_bytes(&template_bytes, data)?;
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(out_path, filled).map_err(|e| CoreError::Template(format!("保存 Word 失败：{}", e)))?;
    Ok(())
}

/// 内存版填充（便于测试）：输入模板 docx 字节，输出填充后的 docx 字节。
pub fn fill_docx_bytes(template_bytes: &[u8], data: &WordRequestData) -> Result<Vec<u8>, CoreError> {
    let reader = std::io::Cursor::new(template_bytes);
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|e| CoreError::Template(format!("模板不是合法 docx（{}）", e)))?;
    let mut doc_xml: Option<String> = None;
    let mut entries: Vec<(String, zip::CompressionMethod, Vec<u8>)> = Vec::new();
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| CoreError::Template(format!("读取模板 zip 失败：{}", e)))?;
        let name = file.name().to_string();
        let method = file.compression();
        let mut buf = Vec::new();
        if !file.is_dir() {
            file.read_to_end(&mut buf)
                .map_err(|e| CoreError::Template(format!("读取 {} 失败：{}", name, e)))?;
        }
        if name == "word/document.xml" {
            let xml = String::from_utf8(buf.clone())
                .map_err(|e| CoreError::Template(format!("document.xml 非 UTF-8：{}", e)))?;
            let new_xml = fill_document_xml(&xml, data)?;
            doc_xml = Some(new_xml);
        }
        entries.push((name, method, buf));
    }
    if doc_xml.is_none() {
        return Err(CoreError::Template(
            "模板缺少 word/document.xml".into(),
        ));
    }
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for (name, method, buf) in entries {
            let data_bytes: &[u8] = if name == "word/document.xml" {
                doc_xml.as_ref().unwrap().as_bytes()
            } else {
                &buf
            };
            let opts = zip::write::SimpleFileOptions::default().compression_method(method);
            writer
                .start_file(name.as_str(), opts)
                .map_err(|e| CoreError::Template(format!("写 zip 条目失败：{}", e)))?;
            writer
                .write_all(data_bytes)
                .map_err(|e| CoreError::Template(format!("写 zip 内容失败：{}", e)))?;
        }
        writer
            .finish()
            .map_err(|e| CoreError::Template(format!("写出 docx 失败：{}", e)))?;
    }
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WordSample;

    fn make_template() -> Vec<u8> {
        // 构造最小可用的 document.xml：1 个表格 30 行，每行 16 个单元格；第 1 行含 2 个 sdt
        let ns = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
        let mut rows = String::new();
        for r in 0..30 {
            rows.push_str("<w:tr>");
            if r == 1 {
                // 第一列普通单元格，第二列是 sdt 控件
                rows.push_str("<w:tc><w:p><w:r><w:t>报告形式 / Report Type:</w:t></w:r></w:p></w:tc>");
                rows.push_str("<w:sdt><w:sdtContent><w:tc><w:p><w:r><w:t>旧报告类型A</w:t></w:r></w:p></w:tc></w:sdtContent></w:sdt>");
                rows.push_str("<w:sdt><w:sdtContent><w:tc><w:p><w:r><w:t>旧报告类型B</w:t></w:r></w:p></w:tc></w:sdtContent></w:sdt>");
                for _ in 0..14 {
                    rows.push_str("<w:tc><w:p><w:r><w:t>x</w:t></w:r></w:p></w:tc>");
                }
            } else {
                for c in 0..16 {
                    // 第 9 行模拟一个合并两列（gridSpan=2）的情况：cells 索引会错位
                    if r == 9 && c == 2 {
                        rows.push_str("<w:tc><w:tcPr><w:gridSpan w:val=\"2\"/></w:tcPr><w:p><w:r><w:t>merged</w:t></w:r></w:p></w:tc>");
                    }
                    if r == 9 && c == 3 {
                        continue; // 被 c==2 的 gridSpan 覆盖
                    }
                    rows.push_str(&format!(
                        "<w:tc><w:p><w:pPr><w:jc w:val=\"left\"/></w:pPr><w:permStart w:id=\"1\"/><w:r><w:rPr><w:b/></w:rPr><w:t>old_{}_{}</w:t></w:r><w:permEnd w:id=\"1\"/></w:p></w:tc>",
                        r, c
                    ));
                }
            }
            rows.push_str("</w:tr>");
        }
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {}><w:body><w:tbl>{}</w:tbl></w:body></w:document>"#,
            ns, rows
        );
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("[Content_Types].xml", opts).unwrap();
            zw.write_all(b"<Types/>").unwrap();
            zw.start_file("word/document.xml", opts).unwrap();
            zw.write_all(xml.as_bytes()).unwrap();
            zw.finish().unwrap();
        }
        buf.into_inner()
    }

    fn sample_data() -> WordRequestData {
        WordRequestData {
            is_oil: false,
            project_no: "PN-001".into(),
            report_type: "正式报告，内部使用 / Formal report for internal".into(),
            background: "P600 静扭 SN01 做硬度".into(),
            samples: vec![
                WordSample {
                    sample_name: "SN01".into(),
                    quantity: "1".into(),
                    material: "/".into(),
                    condition: "渗碳淬火".into(),
                    test_item: "做硬度".into(),
                    criterion: "/".into(),
                    additional: "/".into(),
                },
                WordSample {
                    sample_name: "SN02".into(),
                    quantity: "2".into(),
                    material: "20CrMnTi".into(),
                    condition: "/".into(),
                    test_item: "看金相".into(),
                    criterion: "GB/T".into(),
                    additional: "/".into(),
                },
            ],
            receive_date: "2026-01-05".into(),
            expected_date: "2026-01-08".into(),
        }
    }

    fn extract_document_xml(docx: &[u8]) -> String {
        let mut ar = zip::ZipArchive::new(std::io::Cursor::new(docx.to_vec())).unwrap();
        let mut f = ar.by_name("word/document.xml").unwrap();
        let mut s = String::new();
        f.read_to_string(&mut s).unwrap();
        s
    }

    fn cell_texts(xml: &str) -> Vec<Vec<String>> {
        let doc = Document::parse(xml).unwrap();
        let tbl = doc.descendants().find(|n| is_w(n, "tbl")).unwrap();
        let mut out = Vec::new();
        for tr in child_elements(tbl, "tr") {
            let mut row = Vec::new();
            for tc in child_elements(tr, "tc") {
                let t: String = tc
                    .descendants()
                    .filter(|n| is_w(n, "t"))
                    .filter_map(|n| n.text())
                    .collect();
                row.push(t);
            }
            out.push(row);
        }
        out
    }

    #[test]
    fn fills_all_positions_and_clears_old_text() {
        let tpl = make_template();
        let data = sample_data();
        let out = fill_docx_bytes(&tpl, &data).unwrap();
        let xml = extract_document_xml(&out);
        // run 级检查：旧 run 已移除，新 run 存在，permStart 保留
        assert!(!xml.contains("old_2_4"));
        assert!(xml.contains("PN-001"));
        assert!(xml.contains("w:eastAsia=\"宋体\""));
        assert!(xml.contains("w:ascii=\"Arial\""));
        assert!(xml.contains("w:sz w:val=\"20\""));
        assert!(xml.contains("permStart"));
        assert!(xml.contains(">2026.1.8<")); // 期望完成日期
        assert!(xml.contains(">2026.1.5<")); // 收样日期
        // 报告形式写进第 2 个 sdt
        let doc = Document::parse(&xml).unwrap();
        let tbl = doc.descendants().find(|n| is_w(n, "tbl")).unwrap();
        let rows = child_elements(tbl, "tr");
        let sdt_texts: Vec<String> = rows[1]
            .descendants()
            .filter(|n| is_w(n, "sdt"))
            .map(|s| s.descendants().filter(|n| is_w(n, "t")).filter_map(|n| n.text()).collect())
            .collect();
        assert_eq!(sdt_texts[0], "旧报告类型A");
        assert_eq!(sdt_texts[1], "正式报告，内部使用 / Formal report for internal");

        // 网格列校验（第 9 行有 gridSpan 合并，cell 7/9 仍需对应正确 tc）
        let grid_row9 = {
            let cells = row_grid_cells(rows[9]);
            let txt = |i: usize| -> String {
                cells[i].descendants().filter(|n| is_w(n, "t")).filter_map(|n| n.text()).collect()
            };
            (txt(1), txt(6), txt(7), txt(9))
        };
        assert_eq!(grid_row9, ("SN01".into(), "1".into(), "/".into(), "渗碳淬火".into()));
        let grid_row17 = {
            let cells = row_grid_cells(rows[17]);
            let txt = |i: usize| -> String {
                cells[i].descendants().filter(|n| is_w(n, "t")).filter_map(|n| n.text()).collect()
            };
            (txt(0), txt(8), txt(10), txt(15))
        };
        assert_eq!(grid_row17, ("做硬度".into(), "1".into(), "/".into(), "/".into()));
        // 第二行样品
        let grid_row18 = {
            let cells = row_grid_cells(rows[18]);
            let txt = |i: usize| -> String {
                cells[i].descendants().filter(|n| is_w(n, "t")).filter_map(|n| n.text()).collect()
            };
            (txt(0), txt(8), txt(10), txt(15))
        };
        assert_eq!(grid_row18, ("看金相".into(), "2".into(), "GB/T".into(), "/".into()));
        // 未填写的样品行被清空
        let grid_row19 = {
            let cells = row_grid_cells(rows[19]);
            let txt = |i: usize| -> String {
                cells[i].descendants().filter(|n| is_w(n, "t")).filter_map(|n| n.text()).collect()
            };
            (txt(0), txt(8), txt(10), txt(15))
        };
        assert_eq!(grid_row19, (String::new(), String::new(), String::new(), String::new()));
    }

    #[test]
    fn fill_docx_roundtrip_preserves_entries() {
        let tpl = make_template();
        let tmp = tempfile::tempdir().unwrap();
        let tpl_path = tmp.path().join("tpl.docx");
        let out_path = tmp.path().join("out.docx");
        fs::write(&tpl_path, &tpl).unwrap();
        fill_docx(&tpl_path, &out_path, &sample_data()).unwrap();
        let bytes = fs::read(&out_path).unwrap();
        let mut ar = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert!(ar.by_name("[Content_Types].xml").is_ok());
        assert!(ar.by_name("word/document.xml").is_ok());
        let _ = cell_texts(&extract_document_xml(&fs::read(&out_path).unwrap()));
    }

    #[test]
    fn word_date_and_default_filename() {
        assert_eq!(word_date("2026-01-08"), "2026.1.8");
        assert_eq!(word_date("2026-12-25"), "2026.12.25");
        assert_eq!(word_date("bad"), "bad");
        assert_eq!(
            default_filename(true, "P600", "", "2026-01-05"),
            "RF_OC_15704-5_E_化学实验室测试申请单_P600_油品分析_2026-01-05.docx"
        );
        assert_eq!(
            default_filename(false, "A/B", "强:度", "2026-01-05"),
            "RF_OC_15704-4_F_物理实验室测试申请单_A-B_强-度_2026-01-05.docx"
        );
    }
}