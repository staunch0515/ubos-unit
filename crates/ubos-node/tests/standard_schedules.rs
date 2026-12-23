//! The node drives the schedules of the standard (STD-TXN-095; PH-3 step 6b, DEC-124): a
//! Server in the `server` preset over a memory VAE with one neutral class, a `Schedule`
//! object on `main` and a service principal. The test owns the node's test clock, so it
//! is the only test of this binary.

use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use ubos_node::identity::Identity;
use ubos_node::server::{Preset, Server, VaeHandle, memory_vae_with};
use ubos_node::services::MemJobQueue;

const COUNTER: &str = "01890a5d-ac9f-7021-8000-000000000001";
const LOGIC: &str = "01890a5d-ac9f-7022-8000-000000000001";
const EVERY_MINUTE: &str = "01890a5d-ac9f-7023-8000-000000000001";
const NIGHTLY: &str = "01890a5d-ac9f-7023-8000-000000000002";
const KEY: &str = "acme/acme";

fn classes() -> Value {
    json!([{
        "name": "Counter", "namespace": "acme.desk", "kind": "definition", "parent": "DataObject",
        "label": "Counter", "description": "A counter", "schema_version": 1,
        "fields": [{"name": "name", "type": "text", "label": "Name", "description": "Name", "required": true},
            {"name": "count", "type": "integer", "label": "Count", "description": "Count"},
            {"name": "last", "type": "text", "label": "Last", "description": "The last slot"}],
        "ports": [{"name": "bump", "kind": "command", "description": "Count one firing",
            "params": [{"name": "slot", "type": "text", "label": "Slot", "description": "Slot"}],
            "permission": "counter.bump", "impl": "acme.desk#bump"}],
    }])
}

fn counter(h: &VaeHandle) -> Value {
    h.call_blocking("read", json!({"branch": "main", "object_id": COUNTER}))
        .expect("counter")["body"]
        .clone()
}

#[test]
fn the_node_fires_the_slots_of_a_standard_schedule_as_its_principal() {
    ubos_node::clock::set(Some("2027-03-01T00:00:30Z")).expect("clock");
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let id = Arc::new(Identity::memory("acme", "acme").expect("identity"));
    let jobs_did = id
        .create_principal("service", "the jobs of the desk", Some("desk.jobs"), None)
        .expect("principal")["did"]
        .as_str()
        .expect("did")
        .to_string();
    let queue = Arc::new(MemJobQueue::default());
    let (q, run_as) = (queue.clone(), jobs_did.clone());
    let handle = VaeHandle::spawn(move || {
        let mut vae = memory_vae_with(Some(&classes()), None, Some(q))?;
        let logic = json!({"name": "acme.desk", "abi": "1.0", "profile": "standard",
            "capabilities": ["commit", "read"], "exports": ["bump"],
            "state": "committed", "tier": "host",
            "source": {"functions": {"bump": {"params": ["slot"], "body": [
                {"do": "read.get", "args": {"target": "self_id"}, "as": "c"},
                {"do": "commit.update", "args": {"target": "self_id",
                    "set": {"count": "c.fields.count + 1", "last": "params.slot"}}},
                {"return": "\"counted\""}]}}}});
        let policy = |n: u8, name: &str, source: &str| {
            json!({"op": "create", "object_id": format!("01890a5d-ac9f-7024-8000-00000000000{n}"),
                "class": "Policy", "slug": name, "body": {"name": name, "description": name, "source": source}})
        };
        let schedule = |oid: &str, name: &str, cron: &str, misfire: &str| {
            json!({"op": "create", "object_id": oid, "class": "Schedule", "slug": name,
                "body": {"name": name, "rule": {"cron": cron}, "time_zone": "UTC",
                    "misfire": misfire, "run_as": run_as,
                    "target": {"kind": "port", "target": COUNTER, "port": "bump",
                        "params": {"slot": {"expr": "text(params.slot)"}}}}})
        };
        vae.call("create_branch", &json!({"name": "feature/desk", "from": "main"}))?;
        vae.call("commit", &json!({"branch": "feature/desk", "changes": [
            {"op": "create", "object_id": LOGIC, "class": "Logic", "slug": "acme-desk", "body": logic},
            {"op": "create", "object_id": COUNTER, "class": "Counter", "slug": "c-1",
                "body": {"name": "Firings", "count": 0}},
            // only the service principal of the schedules may call the port
            policy(1, "desk-jobs", "permit(principal in UBOS::Role::\"desk.jobs\", action == UBOS::Action::\"counter.bump\", resource);"),
            policy(2, "desk-logic", "permit(principal, action, resource) when { context has origin_port && context has origin_asset && context.origin_asset == \"acme.desk\" };"),
            schedule(EVERY_MINUTE, "every-minute", "* * * * *", "fire_all"),
            // a schedule that is off fires nothing
            {"op": "create", "object_id": NIGHTLY, "class": "Schedule", "slug": "nightly",
                "body": {"name": "nightly", "rule": {"cron": "* * * * *"}, "time_zone": "UTC",
                    "enabled": false, "run_as": run_as,
                    "target": {"kind": "port", "target": COUNTER, "port": "bump", "params": {"slot": "off"}}}},
        ]}))?;
        vae.call("verify_asset", &json!({"branch": "feature/desk", "object_id": LOGIC}))?;
        // configuration reaches `main` through a change set (STD-VER-012)
        let cs = "01890a5d-ac9f-7025-8000-000000000001";
        vae.call("change_set", &json!({"action": "open", "id": cs, "source": "feature/desk",
            "target": "main", "title": "the desk"}))?;
        vae.call("change_set", &json!({"action": "submit", "id": cs}))?;
        vae.call("change_set", &json!({"action": "approve", "id": cs,
            "approver": "did:ubos:acme:01900000-0000-7000-8000-000000000021"}))?;
        vae.call("change_set", &json!({"action": "merge", "id": cs}))?;
        Ok(vae)
    })
    .expect("VAE");
    let server = Server::single_with(
        handle.clone(),
        id,
        None,
        Some(queue),
        Preset::Server,
        "acme",
        "acme",
    );
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .expect("listener");
    rt.spawn(server.clone().serve_with(listener));
    let run_due = || {
        rt.block_on(server.run_due(KEY, &handle, None, None))
            .expect("run due")
    };
    // the Server opens its VAE at start; the first evaluation sets the cursor of the
    // schedule and fires nothing
    let opened = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        handle
            .call_blocking("host.work_counts", json!({}))
            .is_ok_and(|_| server.access() == ubos_node::server::Access::Policy)
    });
    assert!(opened, "the Server runs with policy access");
    std::thread::sleep(Duration::from_millis(1500));
    run_due();
    assert_eq!(counter(&handle)["count"], json!(0));

    // three minutes later: the slots 00:01, 00:02 and 00:03 are due, and each is fired
    // once (`fire_all`) by a job, as the service principal of the schedule
    ubos_node::clock::set(Some("2027-03-01T00:03:10Z")).expect("clock");
    // (the leader's loop evaluates every second as well; whichever comes first enqueues)
    run_due();
    let fired = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        counter(&handle)["count"] == json!(3)
    });
    let c = counter(&handle);
    let jobs = handle
        .call_blocking("list_objects", json!({"class": "Job", "branch": "main"}))
        .map(|l| {
            l["objects"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|j| {
                    handle
                        .call_blocking("read", json!({"branch": "main", "object_id": j}))
                        .map(|j| j["body"].clone())
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>()
        });
    assert!(fired, "three slots are fired: {c}; jobs {jobs:?}");
    assert_eq!(c["last"], json!("2027-03-01T00:03:00.000000Z"), "{c}");
    // evaluated again at the same time: nothing more
    run_due();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(counter(&handle)["count"], json!(3));
    // the firing is a process of the schedule's principal, triggered by the slot
    let slot = "2027-03-01T00:02:00.000000Z";
    let again = handle
        .call_blocking(
            "fire_schedule",
            json!({"branch": "main", "schedule": EVERY_MINUTE, "slot": slot}),
        )
        .expect("fire again");
    assert_eq!(again["status"], json!("duplicate"), "{again}");
    let p = handle
        .call_blocking("process_info", json!({"process_id": again["process_id"]}))
        .expect("process");
    assert_eq!(
        (p["initiator"].as_str(), p["state"].as_str()),
        (Some(jobs_did.as_str()), Some("committed")),
        "{p}"
    );
    // the jobs of the slots are done
    let job = ubos_node::platform::standard_job_id(EVERY_MINUTE, slot).expect("job id");
    let j = handle
        .call_blocking("read", json!({"branch": "main", "object_id": job}))
        .expect("job");
    assert_eq!(j["body"]["state"], json!("succeeded"), "{j}");
    assert_eq!(j["body"]["result"]["status"], json!("fired"), "{j}");
    ubos_node::clock::set(None).expect("clock");
}
