//! `wundur-mcp` against a stand-in window: a call that waits (an Allow card, a model job)
//! must not hold up the agent's other calls.

#![cfg(unix)]

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use interprocess::local_socket::traits::ListenerExt as _;
use interprocess::local_socket::{GenericFilePath, ListenerOptions, ToFsName};
use serde_json::{Value, json};

#[test]
fn a_slow_call_does_not_hold_up_a_fast_one() {
    let dir = std::env::temp_dir().join(format!("wundur-mcp-bridge-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("hooks.sock");
    let listener = ListenerOptions::new().name(sock.as_path().to_fs_name::<GenericFilePath>().unwrap()).try_overwrite(true).create_sync().unwrap();
    // The stand-in window: answers "slow" after 3 seconds, anything else at once.
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut line = String::new();
                let mut reader = BufReader::new(&stream);
                if reader.read_line(&mut line).is_err() {
                    return;
                }
                let v: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
                let tool = v["payload"]["tool"].as_str().unwrap_or_default().to_string();
                if v["payload"]["list"] == json!(true) {
                    let _ = (&stream).write_all(b"{\"tools\":[]}\n");
                    return;
                }
                if tool == "slow" {
                    std::thread::sleep(Duration::from_secs(3));
                }
                let _ = (&stream).write_all(format!("{}\n", json!({ "text": format!("{tool} done"), "error": false })).as_bytes());
            });
        }
    });

    let mut child = Command::new(env!("CARGO_BIN_EXE_wundur-mcp"))
        .args([sock.to_str().unwrap(), "token"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let call = |id: u64, name: &str| json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": {} } }).to_string();
    let start = Instant::now();
    writeln!(stdin, "{}", call(1, "slow")).unwrap();
    writeln!(stdin, "{}", call(2, "fast")).unwrap();
    stdin.flush().unwrap();

    let mut first = String::new();
    out.read_line(&mut first).unwrap();
    let first: Value = serde_json::from_str(&first).unwrap();
    assert_eq!(first["id"], json!(2), "the fast call answers first: {first}");
    assert!(start.elapsed() < Duration::from_secs(2), "and without waiting for the slow one");
    assert_eq!(first["result"]["content"][0]["text"], json!("fast done"));

    let mut second = String::new();
    out.read_line(&mut second).unwrap();
    let second: Value = serde_json::from_str(&second).unwrap();
    assert_eq!(second["id"], json!(1));
    assert_eq!(second["result"]["content"][0]["text"], json!("slow done"));

    drop(stdin);
    let _ = child.kill();
    let _ = std::fs::remove_dir_all(&dir);
}
