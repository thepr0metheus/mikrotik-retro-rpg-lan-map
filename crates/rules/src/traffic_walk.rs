//! One walk as the details show it, and the same walk as the picture tells it: who usually lives behind its door and who is at its far end.
//! Python passed these around as dictionaries that grew a field at each step; here each step has a type, and the page still reads the
//! fields it always read, in their order.

use crate::overseas::{Overseas, Whose};
use crate::ports::Door;
use crate::tongue::Tongue;
use serde_json::{Map, Value, json};

/// How the router named a far end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Called {
    /// The name in his cache now: a fact about this moment.
    Now(String),
    /// A name he gave the address before, which his cache has since let go of: what stood at that address lately.
    Remembered(String),
    /// Neither: the address stays a bare number.
    Unnamed,
}

impl Called {
    /// The name; `None` when there is none. An empty name is no name, as it never was.
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Now(name) | Self::Remembered(name) => Some(name.as_str()).filter(|name| !name.is_empty()),
            Self::Unnamed => None,
        }
    }

    /// Whether the name is a remembered one rather than the router's answer now.
    pub fn remembered(&self) -> bool {
        matches!(self, Self::Remembered(name) if !name.is_empty())
    }
}

/// Where an address walks: one far end, the road it belongs to, the port and the protocol, and how many connections go there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Walk {
    /// The far end's address.
    pub to: String,
    /// How the router named the far end.
    pub called: Called,
    /// The end of the road the walk belongs to — a castle's key, `Roads::INTERNET`, `Roads::ROUTER`, or `Roads::SHOUT` for a walk no cart
    /// can pick up. Python called it `where`, which Rust keeps for itself.
    pub road: String,
    /// The port, as the router wrote it; "" when he wrote none.
    pub port: String,
    /// The protocol, as the router wrote it; "" when he wrote none.
    pub protocol: String,
    /// How many connections.
    pub count: usize,
}

impl Walk {
    /// As the details read it: `{"to", "name", "remembered", "where", "port", "protocol", "count"}`.
    pub fn payload(&self) -> Value {
        Value::Object(self.fields())
    }

    fn fields(&self) -> Map<String, Value> {
        let mut fields = Map::new();
        fields.insert("to".into(), json!(self.to));
        // absent-ok: a far end with no name is written with an empty one, which the page reads as a bare number.
        fields.insert("name".into(), json!(self.called.name().unwrap_or("")));
        fields.insert("remembered".into(), json!(self.called.remembered()));
        fields.insert("where".into(), json!(self.road));
        fields.insert("port".into(), json!(self.port));
        fields.insert("protocol".into(), json!(self.protocol));
        fields.insert("count".into(), json!(self.count));
        fields
    }
}

/// A walk as the picture tells it: what usually lives behind its door, in the picture's language, and who is at its far end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trip {
    /// The walk.
    pub walk: Walk,
    /// Who usually lives behind the door, said in the picture's language; `None` when the number says nothing.
    pub about: Option<String>,
    /// Who is at the far end, and how that came to be known.
    pub whose: Whose,
}

impl Trip {
    /// The walk told in `tongue`, its far end read against `overseas`.
    pub fn of(walk: Walk, tongue: &Tongue, overseas: &Overseas) -> Self {
        let about = Door::behind(&walk.port, &walk.protocol).map(|key| tongue.say(key, &[]));
        // absent-ok: no name claims no house, and the address alone is asked.
        let name = walk.called.name().unwrap_or("");
        let whose = overseas.whose(name, &walk.to, walk.called.remembered());
        Self { walk, about, whose }
    }

    /// As the page reads it: the walk's own fields, then `about`, `house`, `guessed` and `by`.
    pub fn payload(&self) -> Value {
        let mut fields = self.walk.fields();
        // absent-ok: a door whose number says nothing has an empty caption, which the page leaves out.
        fields.insert("about".into(), Value::String(self.about.clone().unwrap_or_default()));
        if let Value::Object(whose) = self.whose.payload() {
            fields.extend(whose);
        }
        Value::Object(fields)
    }
}

/// The connections along one road: from where, to where, how many, and who rides it, the most talkative first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ride {
    /// The end it starts from.
    pub source: String,
    /// The end it leads to.
    pub target: String,
    /// How many connections.
    pub count: usize,
    /// Who rides it, the most talkative first, `Traffic::MOST` of them at most.
    pub who: Vec<Rider>,
}

impl Ride {
    /// As the page reads it: `{"from", "to", "count", "who"}`.
    pub fn payload(&self) -> Value {
        json!({
            "from": self.source,
            "to": self.target,
            "count": self.count,
            "who": self.who.iter().map(Rider::payload).collect::<Vec<_>>(),
        })
    }
}

/// One who rides a road, and with how many connections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rider {
    /// The address.
    pub ip: String,
    /// How many connections.
    pub count: usize,
}

impl Rider {
    /// As the page reads it: `{"ip", "count"}`.
    pub fn payload(&self) -> Value {
        json!({"ip": self.ip, "count": self.count})
    }
}
