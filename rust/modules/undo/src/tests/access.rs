//! The route asks the access policy and refuses a broken request.

use std::sync::Arc;

use fdash_application::testing::TestCore;
use fdash_contracts::RouteName;
use fdash_core_api::ApiRequest;
use fdash_core_api::modules::ModuleRoute;
use fdash_core_api::testing::route_problems;
use fdash_json::Json;

use super::operations::mv;
use super::world::World;
use crate::api::routes;

/// The job `j1` moved a file.
fn connect(core: &TestCore) -> Vec<ModuleRoute> {
    let world = World::on(core);
    world.job("j1", vec![mv("/media/docs/a.txt", "/media/out/a.txt")]);
    routes(Arc::new(core.deps()))
}

fn probe(name: RouteName) -> Option<ApiRequest> {
    (name == RouteName::UndoJob).then(|| ApiRequest {
        params: Some(Json::parse(r#"{"id":"j1"}"#).unwrap()),
        ..ApiRequest::default()
    })
}

#[test]
fn every_route_asks_the_policy_and_refuses_a_broken_request() {
    assert_eq!(route_problems(connect, probe), [""; 0]);
}
