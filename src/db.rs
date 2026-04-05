use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

use crate::models::Lockbox;

pub type Db = Arc<Mutex<HashMap<Uuid, Lockbox>>>;