//! 출력. 사람용은 짧게(토큰은 정의보다 결과에서 더 샌다), `--json`은 그대로 기계용.

use std::path::Path;

use akasha_core::doctor::{Finding, Level};
use akasha_core::memory::{self, Memory};
use akasha_core::model::{Project, Rule};
use akasha_core::query::{rule_applies, Hit};
use akasha_core::scan::ScanReport;
use akasha_core::store::{InitResult, Knowledge};
use akasha_core::text::one_line;
use serde_json::{json, Value};

fn print_json(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).expect("직렬화"));
}

fn project_memories<'a>(p: &Project, mems: &'a [Memory]) -> Vec<&'a Memory> {
    mems.iter().filter(|m| p.scan.memory_dirs.contains(&m.short)).collect()
}

pub fn project(k: &Knowledge, mems: &[Memory], p: &Project, json: bool) {
    let applied: Vec<&Rule> = k.rules.iter().filter(|r| rule_applies(r, p)).collect();
    let confirmed = applied.iter().filter(|r| r.status == "global" || r.status == "project").count();
    let candidates = applied.iter().filter(|r| r.status == "candidate").count();
    let pm = project_memories(p, mems);
    if json {
        print_json(&json!({
            "project": p,
            "rules": { "applied": confirmed, "candidates": candidates,
                       "ids": applied.iter().map(|r| &r.id).collect::<Vec<_>>() },
            "memories": pm.iter().map(|m| m.reference()).collect::<Vec<_>>(),
        }));
        return;
    }
    let missing = if p.is_missing() { "  [경로 사라짐]" } else { "" };
    println!("{}  {}{missing}", p.name, p.id);
    println!("  경로    {}", p.path);
    if !p.scan.stack.is_empty() {
        println!("  스택    {}", p.scan.stack.join(", "));
    }
    if let Some(g) = &p.scan.git {
        let mut parts = Vec::new();
        if let Some(b) = &g.branch {
            parts.push(b.clone());
        }
        if let Some(n) = g.commits {
            parts.push(format!("커밋 {n}"));
        }
        if let Some(l) = &g.last_commit {
            parts.push(format!("최근 {l}"));
        }
        if let Some(f) = &g.first_commit {
            parts.push(format!("처음 {f}"));
        }
        if !g.worktrees.is_empty() {
            parts.push(format!("worktree {}", g.worktrees.len()));
        }
        println!("  git     {}", parts.join(" · "));
        if let Some(r) = &g.remote {
            println!("  원격    {r}");
        }
    }
    if p.scan.has_tasks == Some(true) {
        println!("  작업    docs/TASKS.md");
    }
    if let Some(r) = &p.rating {
        let label = match r.ui.as_str() {
            "exemplary" => "모범",
            "ok" => "보통",
            _ => "문제",
        };
        println!("  UI 평가 {label}{}", r.reason.as_deref().map(|s| format!(" — {s}")).unwrap_or_default());
    }
    println!("  규칙    적용 {confirmed} · 후보 {candidates}  (akasha rules --project {})", p.id);
    println!("  메모리  {}개{}", pm.len(), if pm.is_empty() { String::new() } else { format!("  (akasha memory find {})", p.name) });
    if let Some(n) = &p.notes {
        println!("  메모    {}", one_line(n, 100));
    }
}

pub fn project_list(found: &[&Project], json: bool) {
    if json {
        print_json(&json!({ "matches": found }));
        return;
    }
    println!("여러 프로젝트가 맞습니다 — 이름이나 ID를 더 정확히:");
    for p in found {
        println!("  {:<20} {}  {}", p.id, p.name, p.path);
    }
}

pub fn rules(list: &[&Rule], json: bool) {
    if json {
        print_json(&json!({ "rules": list }));
        return;
    }
    if list.is_empty() {
        println!("(조건에 맞는 규칙 없음)");
        return;
    }
    for r in list {
        let ex = if r.exemplars.is_empty() { String::new() } else { format!(" · 모범 {}", r.exemplars.join(",")) };
        println!("{} [{}] {} — {}{ex}", r.id, r.status_label(), r.title, one_line(&r.scope.text, 60));
    }
    println!("({}건 · 상세: akasha rule <ID>)", list.len());
}

pub fn rule(k: &Knowledge, mems: &[Memory], r: &Rule, json: bool) {
    if json {
        print_json(&json!({ "rule": r }));
        return;
    }
    println!("{} [{}] {}", r.id, r.status_label(), r.title);
    println!("  영역    {}", r.domain);
    let mut scope = r.scope.text.clone();
    if !r.scope.stacks.is_empty() {
        scope.push_str(&format!(" (스택: {})", r.scope.stacks.join(", ")));
    }
    if !r.scope.projects.is_empty() {
        scope.push_str(&format!(" (프로젝트: {})", r.scope.projects.join(", ")));
    }
    println!("  범위    {scope}");
    println!("  이유    {}", r.rationale);
    if let Some(b) = &r.body {
        println!("  세부\n{}", indent(b, 4));
    }
    for e in &r.evidence {
        let desc = if e.reference.starts_with("mem:") {
            memory::find_ref(mems, &e.reference).and_then(|m| m.description.clone())
        } else {
            k.project(&e.reference).map(|p| p.name.clone())
        };
        let note = e.note.as_deref().or(desc.as_deref()).map(|s| format!(" — {}", one_line(s, 80))).unwrap_or_default();
        println!("  근거    {}{note}", e.reference);
    }
    if !r.applies_to.is_empty() {
        println!("  따름    {}", r.applies_to.join(", "));
    }
    if !r.weak_at.is_empty() {
        println!("  반례    {}", r.weak_at.join(", "));
    }
    for x in &r.exemplars {
        let t = k.exemplars.iter().find(|e| &e.id == x).map(|e| e.title.as_str()).unwrap_or("?");
        println!("  모범    {x} {t}");
    }
    let approved = r.approved.as_ref().map(|a| format!(" · 승인 {} {}", a.by, a.at)).unwrap_or_default();
    println!("  기록    만듦 {} {}{approved}", r.created.by, r.created.at);
}

fn indent(s: &str, n: usize) -> String {
    let pad = " ".repeat(n);
    s.lines().map(|l| format!("{pad}{l}")).collect::<Vec<_>>().join("\n")
}

pub fn memories(hits: &[(&Memory, u32)], json: bool) {
    if json {
        print_json(&json!({ "memories": hits.iter().map(|(m, s)| json!({
            "ref": m.reference(), "description": m.description, "type": m.kind,
            "modified": m.modified, "path": m.path, "score": s,
        })).collect::<Vec<_>>() }));
        return;
    }
    if hits.is_empty() {
        println!("(맞는 메모리 없음)");
        return;
    }
    for (m, _) in hits {
        let d = m.description.as_deref().map(|s| one_line(s, 90)).unwrap_or_default();
        println!("{}  {}  {d}", m.reference(), m.modified.as_deref().unwrap_or(""));
    }
    println!("({}건 · 본문: akasha memory show <mem:…>)", hits.len());
}

pub fn memory_body(m: &Memory, json: bool) {
    if json {
        print_json(&json!({
            "ref": m.reference(), "description": m.description, "type": m.kind,
            "modified": m.modified, "path": m.path, "body": m.body,
        }));
        return;
    }
    println!("{}  ({})", m.reference(), m.path.display());
    if let Some(d) = &m.description {
        println!("{d}");
    }
    println!();
    println!("{}", m.body.trim_end());
}

pub fn hits(hits: &[Hit], json: bool) {
    if json {
        print_json(&json!({ "hits": hits.iter().map(|h| json!({
            "kind": h.kind, "id": h.id, "title": h.title, "score": h.score,
        })).collect::<Vec<_>>() }));
        return;
    }
    if hits.is_empty() {
        println!("(결과 없음)");
        return;
    }
    for h in hits {
        let kind = match h.kind {
            "project" => "프로젝트",
            "rule" => "규칙",
            "decision" => "결정",
            "exemplar" => "모범",
            "conflict" => "충돌",
            _ => "메모리",
        };
        println!("{kind:<4} {}  {}", h.id, one_line(&h.title, 80));
    }
}

pub fn scan_report(r: &ScanReport, dry_run: bool, json: bool) {
    if json {
        print_json(&json!({
            "dryRun": dry_run, "created": r.created, "updated": r.updated,
            "unchanged": r.unchanged, "missing": r.missing,
            "warnings": r.warnings.iter().map(|w| json!({"target": w.target, "message": w.message})).collect::<Vec<_>>(),
        }));
        return;
    }
    let head = if dry_run { "스캔 미리보기(쓰지 않음)" } else { "스캔 완료" };
    println!(
        "{head}: 새 {} · 갱신 {} · 그대로 {} · 사라짐 {}",
        r.created.len(),
        r.updated.len(),
        r.unchanged,
        r.missing.len()
    );
    for (label, list) in [("새", &r.created), ("갱신", &r.updated), ("사라짐", &r.missing)] {
        if !list.is_empty() {
            println!("  {label}: {}", list.join(", "));
        }
    }
    for w in &r.warnings {
        println!("  경고 {}: {}", w.target, one_line(&w.message, 120));
    }
}

pub fn findings(f: &[Finding], json: bool) {
    if json {
        print_json(&json!({ "findings": f.iter().map(|x| json!({
            "level": if x.level == Level::Error { "error" } else { "warn" },
            "target": x.target, "message": x.message,
        })).collect::<Vec<_>>() }));
        return;
    }
    if f.is_empty() {
        println!("문제 없음");
        return;
    }
    for x in f {
        let l = if x.level == Level::Error { "오류" } else { "경고" };
        println!("{l} {}: {}", x.target, one_line(&x.message, 160));
    }
    let errors = f.iter().filter(|x| x.level == Level::Error).count();
    println!("(오류 {errors} · 경고 {})", f.len() - errors);
}

pub fn init(dir: &Path, r: &InitResult, json: bool) {
    if json {
        print_json(&json!({
            "knowledge": dir, "configCreated": r.config_created,
            "locator": r.locator, "previousLocator": r.previous_locator,
        }));
        return;
    }
    if r.config_created {
        println!("knowledge 만듦: {}", dir.display());
    } else {
        println!("knowledge 이미 있음(설정 유지): {}", dir.display());
    }
    println!("위치 파일 기록: {}", r.locator.display());
    if let Some(prev) = &r.previous_locator {
        println!("  (이전 위치 {prev} 를 대체)");
    }
    println!("다음: akasha scan");
}

pub fn proposed(results: &[(String, akasha_core::ops::Proposed)], what: &str, json: bool) {
    use akasha_core::ops::Proposed;
    if json {
        print_json(&json!({ "results": results.iter().map(|(t, p)| match p {
            Proposed::Created(id) => json!({ "title": t, "created": id }),
            Proposed::Duplicate(id) => json!({ "title": t, "duplicate": id }),
        }).collect::<Vec<_>>() }));
        return;
    }
    for (t, p) in results {
        match p {
            Proposed::Created(id) => println!("{id} [후보] 등록 — {} · 앱 결정 대기에 추가됨", one_line(t, 80)),
            Proposed::Duplicate(id) => {
                let hint = if what == "규칙" { format!(" — 근거는 akasha rule evidence {id} --evidence …") } else { String::new() };
                println!("이미 있음: {id} — {}{hint}", one_line(t, 80))
            }
        }
    }
}

pub fn steps(s: &akasha_core::setup::Steps, json: bool) {
    if json {
        print_json(&serde_json::json!({ "steps": s.lines, "warnings": s.warnings }));
        return;
    }
    for l in &s.lines {
        println!("{l}");
    }
    for w in &s.warnings {
        println!("경고: {w}");
    }
}

pub fn exported(file: &Path, ex: &akasha_core::transfer::Exported, json: bool) {
    if json {
        print_json(&json!({
            "file": file, "rules": ex.file.rules.len(), "homeReplaced": ex.home_replaced,
            "warnings": ex.warnings, "skippedProject": ex.skipped_project,
        }));
        return;
    }
    println!("전역 규칙 {}개를 내보냄: {}", ex.file.rules.len(), file.display());
    if !ex.home_replaced.is_empty() {
        println!("  홈 경로를 ~ 로 바꿈: {}", ex.home_replaced.join(", "));
    }
    if ex.skipped_project > 0 {
        println!("  프로젝트 한정 규칙 {}개는 이 PC의 프로젝트에 묶여 있어 빼고 내보냄", ex.skipped_project);
    }
    for w in &ex.warnings {
        println!("경고: {w}");
    }
    println!("새 PC: 앱의 「규칙 목록 → 가져오기」 또는 첫 실행 마법사에서 이 파일을 고르세요");
}

pub fn message(text: &str, json: bool, v: Value) {
    if json {
        print_json(&v);
    } else {
        println!("{text}");
    }
}

pub fn conflicts(k: &Knowledge, json: bool) {
    let open: Vec<_> = k.conflicts.iter().filter(|c| c.status == "open").collect();
    if json {
        print_json(&json!({ "conflicts": open }));
        return;
    }
    if open.is_empty() {
        println!("(열린 충돌 없음)");
        return;
    }
    for c in &open {
        let p = if c.proposal.is_some() { "해소안 있음" } else { "해소안 없음" };
        println!("{} {} — 구성원 {} · {p}", c.id, c.topic, c.members.len());
        for m in &c.members {
            println!("    {} = {}", m.reference, one_line(&m.claim, 90));
        }
    }
}

pub fn memory_list(list: &[&Memory], json: bool) {
    if json {
        print_json(&json!({ "memories": list.iter().map(|m| json!({
            "ref": m.reference(), "kind": m.kind, "description": m.description, "modified": m.modified,
        })).collect::<Vec<_>>() }));
        return;
    }
    let mut folder = "";
    for m in list {
        if m.short != folder {
            folder = &m.short;
            println!("{folder}");
        }
        let kind = m.kind.as_deref().map(|k| format!("[{k}] ")).unwrap_or_default();
        println!("  {}  {kind}{}", m.reference(), m.description.as_deref().map(|d| one_line(d, 70)).unwrap_or_default());
    }
    println!("({}개)", list.len());
}