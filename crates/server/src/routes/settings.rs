//! Who sees the map: the networks it is shown to, chosen by tick box from the networks that may move things.

use crate::answer::{Answer, Handled};
use crate::exchange::Exchange;
use crate::failure::Refusal;
use crate::route::{Body, Gate, Route};
use files::{AudienceError, StoreError};
use rules::Said;
use serde_json::{Value, json};

/// The routes of the settings.
pub struct SettingsRoutes;

impl SettingsRoutes {
    /// Their rows of the table.
    pub fn table() -> Vec<Route> {
        vec![
            Route {
                method: "GET",
                path: "/api/settings",
                handler: Self::settings,
                summary: "Who sees the map: the networks it is shown to, and whether this address may change that.",
                more: "",
                gate: Gate::Watch,
                asks: &["lang"],
                reads_json: false,
                body: Body::Json,
            },
            Route {
                method: "PUT",
                path: "/api/settings",
                handler: Self::choose,
                summary: "Chooses the networks the map is shown to.",
                more: "",
                gate: Gate::Write,
                asks: &[],
                reads_json: true,
                body: Body::Json,
            },
        ]
    }

    fn settings(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        let moving = asked.moving().payload(&asked.tongue());
        Ok(Answer::json(200, &json!({"show": Self::shown(asked), "move": moving})))
    }

    fn choose(asked: &mut Exchange<'_>) -> Handled {
        let verdict = asked.moving();
        asked.allow_write(&verdict)?;
        let body = asked.read_json()?;
        let Some(show) = body.as_object().and_then(|body| body.get("show")) else {
            return Err(Refusal::new(400, Said::of("refuse.want-show")).into());
        };
        asked.app.stores.audience.choose(show, verdict.address()).map_err(|error| match error {
            AudienceError::Refused(said) => Refusal::new(400, said),
            AudienceError::Io(error) => {
                Refusal::new(500, Said::of("refuse.settings-not-saved").with("why", StoreError::strerror(&error)))
            }
        })?;
        Ok(Answer::json(200, &json!({"show": Self::shown(asked)})))
    }

    /// The networks the map is shown to now.
    fn shown(asked: &Exchange<'_>) -> Vec<Value> {
        asked.app.stores.audience.networks().iter().map(|network| Value::from(network.to_string())).collect()
    }
}
