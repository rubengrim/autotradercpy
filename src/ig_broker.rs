use crate::{ig_api::rest_api::IGRestClient, BrokerInterface};

pub struct IGBroker {
    rest_client: IGRestClient,
}

impl BrokerInterface for IGBroker {
    fn get_positions(&self) -> &Vec<crate::Position> {}
}
