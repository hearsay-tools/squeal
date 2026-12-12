//! 032-30. Decode the payload of each TypeScript runner reply and compare both sides
//! of node:sqlite's TEXT boundary. 032-42 replays the same frames through the client.

use rusqlite::Connection;
use squeal_json::{Value, object, parse};
use squeal_keys::failure::{
    CheckError, SourceLocation, describe_failure, describe_runner_failure, failure_text,
};
use squeal_keys::volatile::{TempRoots, VtPattern};

const FRAMES: &str = include_str!("../../../../test/contracts/runner-errors/frames.jsonl");

#[test]
fn typescript_replies_keep_their_failure_text_ids_through_sqlite() {
    let conn = Connection::open_in_memory().unwrap();
    let roots = TempRoots::new(&["/tmp"]);
    let mut names = Vec::new();
    for line in FRAMES.lines() {
        let vector = parse(line).unwrap();
        let name = vector["name"].as_str().unwrap();
        names.push(name.to_owned());
        let payload = vector["frame"]
            .as_str()
            .unwrap()
            .strip_prefix("\u{1}squeal-runner-host ")
            .unwrap();
        let reply = parse(payload).unwrap();
        let result = &reply["r"]["results"][0];
        let errors = result["errors"].as_array().unwrap();
        let location = SourceLocation::from_json(&result["location"]);
        let fresh = describe_runner_failure(&roots, errors, location.as_ref());
        assert_eq!(vector["summary"], Value::from(&fresh.summary), "{name}");
        assert_eq!(
            vector["fingerprint"],
            Value::from(&fresh.fingerprint),
            "{name}"
        );
        // These sequences strip identically on the floor and development Node.
        let projected: Vec<_> = errors.iter().map(CheckError::from).collect();
        assert_eq!(
            fresh,
            describe_failure(&roots, VtPattern::Node22, &projected, location.as_ref()),
            "{name}"
        );

        // The id hashes the summary and the *original* ordered errors, never the projection.
        let stored = failure_text(Some(&fresh.summary), errors).unwrap();
        assert_eq!(vector["id"], stored.id.as_str(), "{name}");
        let bound = conn
            .query_row(
                "SELECT ?, ?, ?",
                (
                    stored.summary.unwrap().to_string_lossy().as_ref(),
                    fresh.fingerprint.to_string_lossy().as_ref(),
                    stored.errors,
                ),
                |row| {
                    Ok(object! {
                        "summary" => row.get::<_, String>(0)?,
                        "fingerprint" => row.get::<_, String>(1)?,
                        "errors" => row.get::<_, String>(2)?,
                    })
                },
            )
            .unwrap();
        assert_eq!(vector["bound"], bound, "{name}");
    }
    assert_eq!(names, ["lone-high", "replacement", "fields", "split-cap"]);
}
