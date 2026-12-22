//! Compile-time checks that client futures can move between threads, so
//! they run on a multi-threaded runtime and inside `tokio::spawn`.

use std::future::Future;

use super::{CommandWaitOptions, SonarrClient};
use crate::Method;
use crate::models::CommandId;

const fn assert_send<F: Future + Send>(_future: &F) {}

const _: fn(&SonarrClient, CommandId) = |client, id| {
    assert_send(&client.series().list(None, None));
    assert_send(&client.series().list_range(None, None, 0..25));
    assert_send(
        &client
            .request(Method::GET, ["api"])
            .send::<serde_json::Value>(),
    );
    assert_send(&client.commands().wait(id, CommandWaitOptions::default()));
    assert_send(&client.tags().list());
    assert_send(&client.settings::<super::settings::Naming>().get());
    assert_send(&client.logs().file("sonarr.txt").write_to(&mut Vec::new()));
};
