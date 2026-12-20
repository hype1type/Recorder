//! 领域层集成测试：覆盖数据格式兼容、自动保存规则、去重、汇总、送测中、失效图片等。

use chrono::NaiveDate;
use recorder_core::email;
use recorder_core::model::*;
use recorder_core::ops;
use recorder_core::rules;
use recorder_core::MemoryStore;

fn fixture_store() -> (tempfile::TempDir, MemoryStore) {
    let tmp = tempfile::tempdir().unwrap();
    let src = include_str!("fixtures/memory.json");
    std::fs::write(tmp.path().join("memory.json"), src).unwrap();
    let store = MemoryStore::new(tmp.path());
    (tmp, store)
}

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn sample_form() -> FormInput {
    FormInput {
        project: "P600".into(),
        part_no: "SN-001".into(),
        sample_type: "内部".into(),
        test_name: "静扭".into(),
        date: "2026-01-10".into(),
        project_no: "PN-01".into(),
        status: STATUS_ACTIVE.into(),
        photo: false,
        send: false,
        report: false,
        report_date: Some("2026-01-11".into()),
    }
}

// ==================== 真实数据（原版 memory.json）兼容性 ====================

#[test]
fn fixture_memory_roundtrips_losslessly() {
    let (_tmp, store) = fixture_store();
    let mem = store.load_memory().unwrap();
    assert!(!mem.records.is_empty(), "fixture 应有记录");
    assert!(mem.custom_projects.is_some());
    // 保存后再读，内容必须完全一致
    store.save_memory(&mem).unwrap();
    let mem2 = store.load_memory().unwrap();
    assert_eq!(mem, mem2);
    // 顶层键顺序与原版一致（新 Memory 默认顺序）
    let text = std::fs::read_to_string(store.paths().memory_file()).unwrap();
    let first_key_pos = |k: &str| text.find(&format!("\"{}\"", k));
    assert!(first_key_pos("projectNumbers").unwrap() < first_key_pos("failureNotes").unwrap());
    assert!(first_key_pos("failureNotes").unwrap() < first_key_pos("records").unwrap());
    assert!(first_key_pos("records").unwrap() < first_key_pos("failureImages").unwrap());
    assert!(first_key_pos("failureImages").unwrap() < first_key_pos("customProjects").unwrap());
}

#[test]
fn fixture_memory_record_and_lab_fields_preserved() {
    let (_tmp, store) = fixture_store();
    let mem = store.load_memory().unwrap();
    let n_records = mem.records.len();
    let n_labs: usize = mem.records.iter().map(|r| r.lab_records.len()).sum();
    assert!(n_records > 50);
    assert!(n_labs > 0);
    // 至少有一条失效记录与一条带问题的送测
    assert!(mem.records.iter().any(|r| r.is_failed()));
    let abnormal = mem
        .records
        .iter()
        .flat_map(|r| r.lab_records.iter())
        .find(|l| l.result_str() == "abnormal");
    if let Some(lab) = abnormal {
        assert!(lab.problem.is_some());
    }
    // 记录的已知字段全部能读出
    for r in &mem.records {
        assert!(!r.id.is_empty());
        assert!(!r.display_name.is_empty());
        assert!(r.category == CATEGORY_DONE || r.category == CATEGORY_DOING);
    }
}

#[test]
fn fixture_init_dedupe_is_idempotent() {
    let (_tmp, store) = fixture_store();
    store
        .update_memory(|mem| {
            ops::init_memory(mem);
            Ok(())
        })
        .unwrap();
    let mem = store.load_memory().unwrap();
    let keys: std::collections::HashSet<String> = mem.records.iter().map(record_key).collect();
    assert_eq!(keys.len(), mem.records.len(), "去重后不应有重复 key");
    let changed = store
        .update_memory(|mem| Ok(ops::init_memory(mem)))
        .unwrap();
    assert!(!changed);
}

// ==================== 未知字段保留 ====================

#[test]
fn unknown_fields_survive_load_and_save() {
    let tmp = tempfile::tempdir().unwrap();
    let json = r#"{
  "records": [
    {"project":"P600","part_no":"A","sample_type":"内部","test_name":"静扭","date":"2026-01-01","project_no":"N","status":"未失效","failure_note":null,"photo":true,"send":false,"report":false,"report_date":null,"lab_records":[{"lab_name":"线切割","requirement":"切","date":"2026-01-01","time":"2026-01-01","future_flag":123}],"id":"r1","category":"进行中","display_name":"x","future_field":"keep-me"}
  ],
  "topFuture": {"a": 1}
}"#;
    std::fs::write(tmp.path().join("memory.json"), json).unwrap();
    let store = MemoryStore::new(tmp.path());
    let mut mem = store.load_memory().unwrap();
    assert_eq!(mem.records[0].extra.get("future_field").unwrap(), "keep-me");
    assert_eq!(mem.records[0].lab_records[0].extra.get("future_flag").unwrap(), 123);
    assert!(mem.extra.contains_key("topFuture"));
    // 通过 update 修改一下再保存
    store
        .update_memory(|m| {
            m.records[0].photo = false;
            Ok(())
        })
        .unwrap();
    let text = std::fs::read_to_string(store.paths().memory_file()).unwrap();
    assert!(text.contains("future_field"));
    assert!(text.contains("future_flag"));
    assert!(text.contains("topFuture"));
    let _ = &mut mem;
}

// ==================== 自动保存 / 分类 / 显示名 ====================

#[test]
fn upsert_form_creates_then_updates_same_record() {
    let (_tmp, store) = fixture_store();
    let mut form = sample_form();
    let first = store
        .update_memory(|m| Ok(ops::upsert_form(m, &form, "2026-01-10").unwrap()))
        .unwrap();
    assert!(first.created);
    assert!(first.record.id.starts_with('r'));
    assert_eq!(first.record.category, CATEGORY_DOING);
    assert_eq!(first.record.display_name, "P600_内部_静扭_SN-001_2026-01-10");
    assert!(first.record.report_date.is_none()); // report 未勾选时日期不保留

    // 加一条送测，模拟主界面送测按钮
    form.photo = true;
    form.report = true;
    form.report_date = Some("2026-01-12".into());
    let second = store
        .update_memory(|m| {
            ops::upsert_form(m, &form, "2026-01-10").unwrap();
            assert!(ops::save_lab_from_form(
                m,
                &form,
                "材料实验室",
                "做硬度",
                "",
                "2026-01-10"
            ));
            Ok(ops::upsert_form(m, &form, "2026-01-10").unwrap())
        })
        .unwrap();
    assert!(!second.created);
    assert_eq!(second.record.id, first.record.id, "同一去重键应更新原记录");
    // 拍照+报告 → 已完成（即使没勾送测）
    assert_eq!(second.record.category, CATEGORY_DONE);
    assert_eq!(second.record.lab_records.len(), 1);
    assert_eq!(second.record.lab_records[0].lab_name, "材料实验室");
    assert_eq!(second.record.lab_records[0].date, "2026-01-10"); // 空日期用今天
    assert_eq!(second.record.lab_records[0].time, "2026-01-10");
    assert_eq!(second.record.report_date.as_deref(), Some("2026-01-12"));
    // 日期变化不会新建（key 不含日期）
    form.date = "2026-02-01".into();
    let third = store
        .update_memory(|m| Ok(ops::upsert_form(m, &form, "2026-02-01").unwrap()))
        .unwrap();
    assert!(!third.created);
    assert_eq!(third.record.id, first.record.id);
    assert_eq!(third.record.lab_records.len(), 1);
}

#[test]
fn upsert_form_incomplete_returns_none() {
    let (_tmp, store) = fixture_store();
    let mut form = sample_form();
    form.part_no = "  ".into();
    let res = store
        .update_memory(|m| Ok(ops::upsert_form(m, &form, "2026-01-10")))
        .unwrap();
    assert!(res.is_none());
}

#[test]
fn failure_note_flow_and_display_name() {
    let (_tmp, store) = fixture_store();
    let mut form = sample_form();
    form.status = STATUS_FAILED.into();
    let key = form.failure_img_key();
    let rec = store
        .update_memory(|m| {
            ops::set_failure_note(m, &key, " 断裂 ");
            Ok(ops::upsert_form(m, &form, "2026-01-10").unwrap().record)
        })
        .unwrap();
    assert_eq!(rec.failure_note.as_deref(), Some("断裂"));
    assert_eq!(rec.display_name, "P600_断裂_内部_静扭_SN-001_2026-01-10");

    // 清空失效说明后回退为 "失效"
    form.status = STATUS_ACTIVE.into();
    let rec2 = store
        .update_memory(|m| {
            ops::set_failure_note(m, &key, "");
            Ok(ops::upsert_form(m, &form, "2026-01-10").unwrap().record)
        })
        .unwrap();
    assert!(rec2.failure_note.is_none());
    assert_eq!(rec2.display_name, "P600_内部_静扭_SN-001_2026-01-10");
    let mem = store.load_memory().unwrap();
    assert!(!mem.failure_notes.contains_key(&key));
}

#[test]
fn custom_project_memory_lifecycle() {
    let (_tmp, store) = fixture_store();
    // EMR4 来自 fixture 的 customProjects
    let projects = store
        .update_memory(|m| {
            ops::add_custom_project(m, "EMR4"); // 已存在不重复
            ops::add_custom_project(m, "新项目");
            ops::add_custom_project(m, "P600"); // 默认项目忽略
            ops::add_custom_project(m, "其他"); // 忽略
            Ok(ops::all_projects(m))
        })
        .unwrap();
    assert_eq!(projects.iter().filter(|p| *p == "EMR4").count(), 1);
    assert!(projects.contains(&"新项目".to_string()));
    assert_eq!(projects.last().unwrap(), "其他");
    // 记忆项目号（自定义项目自动入列）
    let remembered = store
        .update_memory(|m| Ok(ops::remember_project_no(m, "AutoProj", " NO-9 ")))
        .unwrap();
    assert!(remembered);
    let again = store
        .update_memory(|m| Ok(ops::remember_project_no(m, "AutoProj", "NO-9")))
        .unwrap();
    assert!(!again, "值未变化不应提示已记忆");
    // 删除自定义项目同时清除项目号
    store
        .update_memory(|m| {
            assert!(ops::remove_custom_project(m, "AutoProj"));
            assert!(ops::remember_project_no(m, "P600", "PN-P600"));
            // 空值 = 忘记，不弹"已记忆"提示（返回 false）
            assert!(!ops::remember_project_no(m, "P600", ""));
            Ok(())
        })
        .unwrap();
    let mem = store.load_memory().unwrap();
    assert!(!mem.custom_projects.as_ref().unwrap().contains(&"AutoProj".into()));
    assert!(mem.project_no("AutoProj").is_empty());
    assert!(mem.project_no("P600").is_empty());
}

#[test]
fn lab_prefill_returns_last_matching_lab() {
    let (_tmp, store) = fixture_store();
    let form = sample_form();
    store
        .update_memory(|m| {
            ops::upsert_form(m, &form, "2026-01-10");
            ops::save_lab_from_form(m, &form, "材料实验室", "第一次", "2026-01-10", "2026-01-10");
            ops::save_lab_from_form(m, &form, "线切割", "切一下", "2026-01-11", "2026-01-11");
            ops::save_lab_from_form(m, &form, "材料实验室", "第二次", "2026-01-12", "2026-01-12");
            Ok(())
        })
        .unwrap();
    let mem = store.load_memory().unwrap();
    let pre = ops::lab_prefill(&mem, &form, "材料实验室").unwrap();
    assert_eq!(pre.requirement, "第二次");
    assert_eq!(pre.date, "2026-01-12");
    assert!(ops::lab_prefill(&mem, &form, "轴承实验室").is_none());
}

#[test]
fn update_record_syncs_labs_and_recomputes() {
    let (_tmp, store) = fixture_store();
    let form = sample_form();
    let mut rec = store
        .update_memory(|m| Ok(ops::upsert_form(m, &form, "2026-01-10").unwrap().record))
        .unwrap();
    rec.lab_records.push(LabRecord {
        lab_name: "材料实验室".into(),
        requirement: "做硬度".into(),
        date: "2026-01-10".into(),
        time: "2026-01-10".into(),
        ..Default::default()
    });
    rec.lab_records.push(LabRecord {
        lab_name: "线切割".into(),
        requirement: "切开".into(),
        date: "2026-01-10".into(),
        time: "2026-01-10".into(),
        done: Some(true),
        done_date: None,
        ..Default::default()
    });
    rec.photo = true;
    rec.send = true;
    rec.report = false;
    rec.status = STATUS_FAILED.into();
    rec.failure_note = Some("  ".into()); // 空白 → None
    rec.project = "自定义X".into();
    let saved = store
        .update_memory(|m| ops::update_record(m, &rec, "2026-03-01"))
        .unwrap();
    assert_eq!(saved.category, CATEGORY_DOING);
    assert_eq!(saved.display_name, "自定义X_失效_内部_静扭_SN-001_2026-01-10");
    assert!(saved.failure_note.is_none());
    assert_eq!(saved.lab_records[0].done, Some(false));
    assert_eq!(saved.lab_records[0].done_date.as_deref(), Some("2026-03-01"));
    assert_eq!(saved.lab_records[0].retrieved, Some(false));
    assert_eq!(saved.lab_records[1].done, Some(true));
    assert_eq!(saved.lab_records[1].done_date.as_deref(), Some("2026-03-01"));
    let mem = store.load_memory().unwrap();
    assert!(mem.custom_projects.as_ref().unwrap().contains(&"自定义X".into()));
    assert_eq!(ops::find_record(&mem, &saved.id).unwrap().display_name, saved.display_name);
    // 不存在的 id 报错
    let err = store
        .update_memory(|m| ops::update_record(m, &saved.clone(), "2026-03-01"))
        .map(|_| ());
    assert!(err.is_ok());
    let mut ghost = saved.clone();
    ghost.id = "nope".into();
    let e2 = store.update_memory(|m| ops::update_record(m, &ghost, "2026-03-01"));
    assert!(e2.is_err());
}

#[test]
fn move_to_done_and_report_date_and_delete() {
    let (_tmp, store) = fixture_store();
    let rec = store
        .update_memory(|m| Ok(ops::upsert_form(m, &sample_form(), "2026-01-10").unwrap().record))
        .unwrap();
    let moved = store
        .update_memory(|m| ops::move_to_done(m, &rec.id, "2026-02-02"))
        .unwrap();
    assert_eq!(moved.category, CATEGORY_DONE);
    assert_eq!(moved.manually_completed, Some(true));
    assert_eq!(moved.report_date.as_deref(), Some("2026-02-02"));
    let restored = store
        .update_memory(|m| ops::restore_record(m, &rec))
        .unwrap();
    assert_eq!(restored, rec);
    assert_eq!(restored.category, CATEGORY_DOING);
    assert_eq!(restored.report_date, None);
    let updated = store
        .update_memory(|m| ops::set_report_date(m, &rec.id, "2026-02-03"))
        .unwrap();
    assert_eq!(updated.report_date.as_deref(), Some("2026-02-03"));
    let removed = store
        .update_memory(|m| {
            let r = ops::delete_record(m, &rec.id)?;
            m.remove_failure_image_hook();
            Ok(r)
        })
        .unwrap();
    assert_eq!(removed.id, rec.id);
    assert!(ops::find_record(&store.load_memory().unwrap(), &rec.id).is_none());
}

trait MemExt {
    fn remove_failure_image_hook(&mut self);
}
impl MemExt for Memory {
    fn remove_failure_image_hook(&mut self) {}
}

#[test]
fn set_retrieved_checks_index() {
    let (_tmp, store) = fixture_store();
    let form = sample_form();
    let rec = store
        .update_memory(|m| {
            ops::upsert_form(m, &form, "2026-01-10");
            ops::save_lab_from_form(m, &form, "线切割", "切", "2026-01-10", "2026-01-10");
            Ok(ops::upsert_form(m, &form, "2026-01-10").unwrap().record)
        })
        .unwrap();
    store
        .update_memory(|m| ops::set_retrieved(m, &rec.id, 0, true))
        .unwrap();
    let mem = store.load_memory().unwrap();
    assert_eq!(ops::find_record(&mem, &rec.id).unwrap().lab_records[0].retrieved, Some(true));
    let bad = store.update_memory(|m| ops::set_retrieved(m, &rec.id, 9, true));
    assert!(bad.is_err());
}

#[test]
fn dedupe_keeps_record_with_more_labs() {
    let mk = |id: &str, labs: usize| -> Record {
        Record {
            project: "P600".into(),
            part_no: "A".into(),
            sample_type: "内部".into(),
            test_name: "静扭".into(),
            date: "2026-01-01".into(),
            id: id.into(),
            lab_records: (0..labs)
                .map(|i| LabRecord {
                    lab_name: format!("L{}", i),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    };
    let mut mem = Memory {
        records: vec![mk("a", 1), mk("b", 0), mk("c", 3)],
        ..Default::default()
    };
    assert!(ops::dedupe_records(&mut mem));
    assert_eq!(mem.records.len(), 1);
    assert_eq!(mem.records[0].id, "c");
    assert!(!ops::dedupe_records(&mut mem));
}

// ==================== 完成日期 / 汇总 / 送测中 ====================

#[test]
fn completion_info_prefers_report_then_latest_lab() {
    let mut r = Record::default();
    assert_eq!(rules::completion_info(&r), (String::new(), ""));
    r.lab_records = vec![
        LabRecord { done: Some(true), done_date: Some("2026-01-05".into()), ..Default::default() },
        LabRecord { done: Some(false), done_date: Some("2026-01-09".into()), ..Default::default() },
        LabRecord { done: Some(true), done_date: Some("2026-01-07".into()), ..Default::default() },
    ];
    assert_eq!(rules::completion_info(&r), ("2026-01-07".into(), "lab"));
    r.report = true;
    r.report_date = Some("2026-01-08".into());
    assert_eq!(rules::completion_info(&r), ("2026-01-08".into(), "report"));
    r.report_date = None;
    assert_eq!(rules::completion_info(&r), ("2026-01-07".into(), "lab"));
}

fn seed_summary_store() -> (tempfile::TempDir, MemoryStore) {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("memory.json"), "{}").unwrap();
    let store = MemoryStore::new(tmp.path());
    store
        .update_memory(|m| {
            let mk = |project: &str, part: &str, date: &str, cat: &str, photo: bool, labs: usize, report: bool| Record {
                project: project.into(),
                part_no: part.into(),
                sample_type: "内部".into(),
                test_name: "静扭".into(),
                date: date.into(),
                status: STATUS_ACTIVE.into(),
                photo,
                report,
                category: cat.into(),
                display_name: format!("{}_{}_{}", project, part, date),
                id: format!("r{}_{}", part, date),
                lab_records: (0..labs)
                    .map(|i| LabRecord { lab_name: format!("L{}", i), ..Default::default() })
                    .collect(),
                ..Default::default()
            };
            m.records = vec![
                mk("P600", "A", "2026-01-01", CATEGORY_DOING, true, 2, false), // 昨天
                mk("P600", "B", "2026-01-02", CATEGORY_DONE, true, 1, true),  // 今天
                mk("NDE36", "C", "2025-12-20", CATEGORY_DONE, false, 0, false), // 很久以前
                mk("P600", "D", "2026-01-03", CATEGORY_DOING, false, 1, false), // 未来日期
                mk("", "E", "bad-date", CATEGORY_DOING, false, 0, false),
            ];
            Ok(())
        })
        .unwrap();
    (tmp, store)
}

#[test]
fn summary_range_yesterday_and_month() {
    let (_tmp, store) = seed_summary_store();
    let mem = store.load_memory().unwrap();
    let today = day(2026, 1, 2);

    let all = rules::summary_view(&mem, None, today);
    assert_eq!(all.total_records, 5);
    assert!(all.start.is_none());
    let names: Vec<&str> = all.groups.iter().map(|g| g.project.as_str()).collect();
    assert_eq!(names, vec!["", "NDE36", "P600"]); // "" → 未填写，排序在前

    let yesterday = rules::summary_view(&mem, Some(1), today);
    assert_eq!(yesterday.total_records, 1);
    assert_eq!(yesterday.start.as_deref(), Some("2026-01-01"));
    assert_eq!(yesterday.end.as_deref(), Some("2026-01-01"));
    let g = &yesterday.groups[0];
    assert_eq!(g.project, "P600");
    assert_eq!(g.doing.len(), 1);
    assert_eq!(g.done.len(), 0);

    let month = rules::summary_view(&mem, Some(30), today);
    // start = 2025-12-04，end = 2026-01-02：含 12-20、01-01、01-02；未来日期 01-03 不计入
    assert_eq!(month.total_records, 3);
    assert_eq!(month.start.as_deref(), Some("2025-12-04"));
    assert_eq!(month.end.as_deref(), Some("2026-01-02"));
    let p600 = month.groups.iter().find(|g| g.project == "P600").unwrap();
    assert_eq!((p600.total, p600.photo_count, p600.lab_count, p600.report_count), (2, 2, 3, 1));
    assert_eq!(p600.doing.len(), 1);
    assert_eq!(p600.done.len(), 1);
    assert_eq!(month.photo_count, 2);
    assert_eq!(month.lab_count, 3);
    assert_eq!(month.report_count, 1);
    // 无记录时间段返回空视图（保留起止）
    let empty = rules::summary_view(&mem, Some(1), day(2024, 1, 1));
    assert_eq!(empty.total_records, 0);
    assert!(empty.groups.is_empty());
}

#[test]
fn panel_lists_sorts_done_two_ways() {
    let (_tmp, store) = seed_summary_store();
    let mem = store.load_memory().unwrap();
    let (progress, done_time) = rules::panel_lists(&mem.records, "time");
    assert_eq!(progress.len(), 3);
    assert_eq!(done_time.len(), 2);
    assert_eq!(done_time[0].project, "NDE36"); // report_date 为空 → 用 date 2025-12-20
    let (_, done_project) = rules::panel_lists(&mem.records, "project");
    assert_eq!(done_project[0].project, "NDE36");
}

#[test]
fn send_pending_views_filter_correctly() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("memory.json"), "{}").unwrap();
    let store = MemoryStore::new(tmp.path());
    store
        .update_memory(|m| {
            let mk = |id: &str, project: &str, labs: Vec<LabRecord>| Record {
                id: id.into(),
                project: project.into(),
                display_name: id.into(),
                lab_records: labs,
                ..Default::default()
            };
            let lab = |name: &str, done: bool| LabRecord {
                lab_name: name.into(),
                requirement: format!("{}任务", name),
                date: "2026-01-01".into(),
                done: if done { Some(true) } else { None },
                done_date: if done { Some("2026-01-02".into()) } else { None },
                ..Default::default()
            };
            m.records = vec![
                mk("r1", "P600", vec![lab("材料实验室", false), lab("线切割", true)]),
                mk("r2", "P600", vec![lab("线切割", true)]), // P600 还有未完成 → 活跃项目
                mk("r3", "NDE36", vec![lab("油品实验室", true)]), // NDE36 全完成
                mk("r4", "一汽", vec![LabRecord { lab_name: "神秘实验室".into(), requirement: "x".into(), ..Default::default() }]),
                mk("r5", "长安", vec![]), // 无送测 → 不出现
            ];
            Ok(())
        })
        .unwrap();
    let mem = store.load_memory().unwrap();

    let all = rules::send_pending_view(&mem, false, None);
    assert_eq!(all.active.iter().map(|p| p.project.as_str()).collect::<Vec<_>>(), vec!["P600", "一汽"]);
    assert!(all.has_completed);
    assert_eq!(all.completed.len(), 1);
    assert_eq!(all.completed[0].project, "NDE36");
    let p600 = &all.active[0];
    assert_eq!((p600.record_count, p600.lab_count), (2, 3));
    assert_eq!(p600.records[0].labs.len(), 2);

    // 待完成（不选分类）：只展示未完成项；全完成项目不出现
    let pending = rules::send_pending_view(&mem, true, None);
    assert!(!pending.has_completed && pending.completed.is_empty());
    assert_eq!(pending.active.len(), 2);
    let p600p = &pending.active[0];
    assert_eq!(p600p.record_count, 1); // r2 没有未完成项
    assert_eq!(p600p.lab_count, 1);
    assert_eq!(p600p.records[0].record.id, "r1");
    assert_eq!(p600p.records[0].labs[0].index, 0);

    // 待完成 + 分类=材料
    let mat = rules::send_pending_view(&mem, true, Some("材料"));
    assert_eq!(mat.active.len(), 1);
    assert_eq!(mat.active[0].project, "P600");
    assert_eq!(mat.active[0].lab_count, 1);
    assert_eq!(mat.active[0].records[0].labs[0].lab.lab_name, "材料实验室");

    // 待完成 + 分类=其他 → 神秘实验室
    let other = rules::send_pending_view(&mem, true, Some("其他"));
    assert_eq!(other.active.len(), 1);
    assert_eq!(other.active[0].project, "一汽");
    assert_eq!(other.active[0].records[0].labs[0].lab.lab_name, "神秘实验室");

    // 待完成 + 分类=轴承 → 无
    let none = rules::send_pending_view(&mem, true, Some("轴承"));
    assert!(none.active.is_empty());
}

// ==================== 持久化安全 ====================

#[test]
fn corrupt_memory_is_reported_and_never_overwritten() {
    let tmp = tempfile::tempdir().unwrap();
    let bad = "{ this is not json";
    std::fs::write(tmp.path().join("memory.json"), bad).unwrap();
    let store = MemoryStore::new(tmp.path());
    assert!(store.load_memory().is_err());
    let res = store.update_memory(|m| {
        m.records.clear();
        Ok(())
    });
    assert!(res.is_err());
    let still = std::fs::read_to_string(tmp.path().join("memory.json")).unwrap();
    assert_eq!(still, bad, "损坏文件不得被覆盖");
}

#[test]
fn non_object_memory_is_corrupt() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("memory.json"), "[1,2,3]").unwrap();
    let store = MemoryStore::new(tmp.path());
    assert!(store.load_memory().is_err());
}

#[test]
fn atomic_write_leaves_no_temp_files_and_noop_skips_write() {
    let tmp = tempfile::tempdir().unwrap();
    let store = MemoryStore::new(tmp.path());
    let mem = Memory::default();
    store.save_memory(&mem).unwrap();
    let entries: Vec<String> = std::fs::read_dir(tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(entries, vec!["memory.json".to_string()]);

    // 无变化的 update 不改文件修改时间/内容
    let path = tmp.path().join("memory.json");
    let before = std::fs::read(&path).unwrap();
    store
        .update_memory(|m| {
            let _ = m;
            Ok(())
        })
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before);

    // 默认空 memory 写出也带全部顶层键
    let text = String::from_utf8(before).unwrap();
    for k in ["projectNumbers", "failureNotes", "records", "failureImages"] {
        assert!(text.contains(&format!("\"{}\"", k)), "缺少顶层键 {}", k);
    }
}

#[test]
fn failure_image_persist_replace_clear() {
    let (_tmp, store) = fixture_store();
    let key = "P600|PN-01|SN-001";
    // 避免覆盖 fixture 中可能使用的目录（临时目录无 fail_images，正常创建）
    store
        .update_memory(|m| {
            m.failure_images.remove(key);
            store.persist_failure_image(m, key, Some(b"jpeg-one"))?;
            Ok(())
        })
        .unwrap();
    let mem = store.load_memory().unwrap();
    let name1 = mem.failure_img_name(key).unwrap();
    assert!(name1.starts_with("img_") && name1.ends_with(".jpg"));
    let p1 = store.paths().fail_img_dir().join(&name1);
    assert_eq!(std::fs::read(&p1).unwrap(), b"jpeg-one");

    std::thread::sleep(std::time::Duration::from_millis(5));
    store
        .update_memory(|m| store.persist_failure_image(m, key, Some(b"jpeg-two")))
        .unwrap();
    let mem = store.load_memory().unwrap();
    let name2 = mem.failure_img_name(key).unwrap();
    assert_ne!(name1, name2);
    assert!(!p1.exists(), "旧图片应被删除");
    assert_eq!(
        std::fs::read(store.paths().fail_img_dir().join(&name2)).unwrap(),
        b"jpeg-two"
    );

    store
        .update_memory(|m| store.persist_failure_image(m, key, None))
        .unwrap();
    let mem = store.load_memory().unwrap();
    assert!(mem.failure_img_name(key).is_none());
    assert!(!store.paths().fail_img_dir().join(&name2).exists());
    let _ = mem;
}

#[test]
fn email_history_persists_and_attachments_check_existence() {
    let tmp = tempfile::tempdir().unwrap();
    let store = MemoryStore::new(tmp.path());
    let doc = tmp.path().join("申请单.docx");
    std::fs::write(&doc, b"x").unwrap();
    store
        .update_email_history(|h| {
            email::push_history(h, "材料实验室", "to", "a@x.com");
            email::push_history(h, "材料实验室", "to", "b@x.com");
            email::save_lab_attachment(h, "材料实验室", "P600", "SN01", doc.to_str().unwrap());
            Ok(())
        })
        .unwrap();
    let hist = store.load_email_history().unwrap();
    assert_eq!(email::lab_history(&hist, "材料实验室").to, vec!["b@x.com", "a@x.com"]);
    assert_eq!(
        email::get_lab_attachment(&hist, "材料实验室", "P600", "SN01").as_deref(),
        doc.to_str()
    );
    // 兜底 lab:last
    assert_eq!(
        email::get_lab_attachment(&hist, "材料实验室", "OTHER", "OTHER").as_deref(),
        doc.to_str()
    );
    std::fs::remove_file(&doc).unwrap();
    assert!(email::get_lab_attachment(&hist, "材料实验室", "P600", "SN01").is_none());
    // 删除历史
    store
        .update_email_history(|h| {
            email::delete_history(h, "材料实验室", "to", &["b@x.com".to_string()]);
            Ok(())
        })
        .unwrap();
    let hist = store.load_email_history().unwrap();
    assert_eq!(email::lab_history(&hist, "材料实验室").to, vec!["b@x.com"]);
}