//! Store transactions and the change-set record (PH-3 step 6b, DEC-124; findings PK-3 and
//! PK-10 of PH-2 step 7c): `Store::tx_begin`, `tx_commit` and `tx_rollback` on the memory
//! store and on PostgreSQL, and a change-set record kept as given by both.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(29u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    (
        format!("01890a5d-4c00-7002-8000-{:012x}", n),
        format!("01890a5d-4c00-7003-8000-{:012x}", n),
    )
}

fn adapters(test: &str) -> Vec<(&'static str, Adapter)> {
    let mut out = vec![("memory", Adapter::new().expect("memory adapter"))];
    match std::env::var("UBOS_TEST_DATABASE") {
        Ok(url) => {
            let (tenant, vae) = scope(test);
            out.push((
                "postgres",
                Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter"),
            ));
        }
        Err(_) => eprintln!("UBOS_TEST_DATABASE not set: {test} runs in memory only"),
    }
    out
}

fn ok(a: &mut Adapter, op: &str, input: Value) -> Value {
    a.execute(op, &input)
        .unwrap_or_else(|e| panic!("{op}: {e} {:?}", e.details))
}

fn uuid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{:012x}", n)
}

fn note(n: u32, text: &str) -> Value {
    json!({"branch": "main", "changes": [{"op": "create", "object_id": uuid(n),
        "class": "Note", "slug": format!("n-{n}"), "body": {"text": text}}]})
}

fn setup(a: &mut Adapter) {
    ok(a, "set_now", json!({"now": "2026-12-01T09:00:00.000000Z"}));
    ok(
        a,
        "load_genesis",
        json!({"classes": [{"name": "Note", "label": "Note", "namespace": "acme.notes",
            "description": "A note", "parent": "DataObject", "kind": "definition", "schema_version": 1,
            "fields": [{"name": "text", "type": "text", "label": "Text", "description": "Text"}]}]}),
    );
}

fn head(a: &mut Adapter) -> Value {
    ok(a, "branch_info", json!({"branch": "main"}))["head"].clone()
}

/// Commits, records and settings written in a transaction that is rolled back are gone;
/// those of a committed transaction stay; the store works as before afterwards.
#[test]
fn a_store_transaction_applies_whole_or_not_at_all() {
    for (backend, mut a) in adapters("a_store_transaction_applies_whole_or_not_at_all") {
        setup(&mut a);
        ok(&mut a, "commit", note(1, "before"));
        let before = head(&mut a);
        // rolled back: two commits, a branch, a record and a setting
        assert!(a.engine_mut().store.tx_begin().expect("begin"), "{backend}");
        assert_eq!(
            a.engine_mut().store.tx_begin().expect_err("nested").code,
            "ADAPTER.UNSUPPORTED",
            "{backend}"
        );
        ok(&mut a, "commit", note(2, "inside"));
        ok(&mut a, "commit", note(3, "inside"));
        ok(
            &mut a,
            "create_branch",
            json!({"name": "draft/inside", "from": "main"}),
        );
        let st = &mut a.engine_mut().store;
        st.put_buk_rec("staged", &uuid(9), &json!({"done": false}))
            .expect("record");
        st.put_meta("probe", &json!(1)).expect("setting");
        // the transaction reads its own writes
        assert_eq!(
            ok(
                &mut a,
                "read",
                json!({"branch": "main", "object_id": uuid(3)})
            )["body"]["text"],
            "inside",
            "{backend}"
        );
        a.engine_mut().store.tx_rollback().expect("rollback");
        a.engine_mut().branch_cache.clear();
        assert_eq!(head(&mut a), before, "{backend}");
        for n in [2, 3] {
            let e = a
                .execute("read", &json!({"branch": "main", "object_id": uuid(n)}))
                .expect_err("rolled back");
            assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
        }
        let st = &mut a.engine_mut().store;
        assert!(
            st.branch("draft/inside").expect("branch").is_none(),
            "{backend}"
        );
        assert!(
            st.buk_rec("staged", &uuid(9)).expect("record").is_none(),
            "{backend}"
        );
        assert!(st.meta("probe").expect("setting").is_none(), "{backend}");
        assert_eq!(
            st.tx_rollback().expect_err("none open").code,
            "ADAPTER.UNSUPPORTED",
            "{backend}"
        );
        // committed: the same writes stay
        assert!(a.engine_mut().store.tx_begin().expect("begin"), "{backend}");
        ok(&mut a, "commit", note(2, "kept"));
        ok(&mut a, "commit", note(3, "kept"));
        a.engine_mut()
            .store
            .put_meta("probe", &json!(2))
            .expect("setting");
        a.engine_mut().store.tx_commit().expect("commit");
        assert_ne!(head(&mut a), before, "{backend}");
        assert_eq!(
            ok(
                &mut a,
                "read",
                json!({"branch": "main", "object_id": uuid(3)})
            )["body"]["text"],
            "kept",
            "{backend}"
        );
        assert_eq!(
            a.engine_mut().store.meta("probe").expect("setting"),
            Some(json!(2)),
            "{backend}"
        );
        // and the store goes on outside a transaction
        ok(&mut a, "commit", note(4, "after"));
        let h = ok(
            &mut a,
            "history",
            json!({"branch": "main", "object_id": uuid(4)}),
        );
        assert_eq!(
            h["commits"].as_array().map(Vec::len),
            Some(1),
            "{backend} {h}"
        );
    }
}

/// Finding PK-10 (STD-VER-021): a change-set record is kept as given — every member, of
/// any type — and a record written again replaces the earlier one whole.
#[test]
fn a_change_set_record_is_kept_as_given() {
    for (backend, mut a) in adapters("a_change_set_record_is_kept_as_given") {
        setup(&mut a);
        let c = ok(&mut a, "commit", note(1, "x"));
        let head = ok(&mut a, "branch_info", json!({"branch": "main"}))["head"].clone();
        let st = &mut a.engine_mut().store;
        let id = uuid(0x70);
        assert_eq!(st.change_set_rec(&id).expect("read"), None, "{backend}");
        let given = json!({"target": "main", "merge": null, "opened_by": "did:web:a.example",
            "install": [3, 4], "note": {"text": "kept", "n": 1.5}, "flag": true});
        st.put_change_set_rec(&id, &given).expect("write");
        assert_eq!(
            st.change_set_rec(&id).expect("read"),
            Some(given.clone()),
            "{backend}"
        );
        // the merge commit and a submitter join the record; the other members stay
        let mut merged = given.clone();
        merged["merge"] = head.clone();
        merged["submitted_by"] = json!("did:web:b.example");
        st.put_change_set_rec(&id, &merged).expect("write");
        assert_eq!(
            st.change_set_rec(&id).expect("read"),
            Some(merged),
            "{backend} {c}"
        );
        // a record written again replaces the earlier one
        let small = json!({"target": "main", "merge": null});
        st.put_change_set_rec(&id, &small).expect("write");
        assert_eq!(
            st.change_set_rec(&id).expect("read"),
            Some(small),
            "{backend}"
        );
    }
}
