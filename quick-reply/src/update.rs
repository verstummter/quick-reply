//! Tells the user once per version when the plugin repository lists a newer one, since a plugin
//! installed from a link never gets Sunbird's update prompt.

use crate::sunbird::plugin::{
   http::{
      Method,
      Request,
      fetch,
   },
   json::Value,
   storage,
   ui::toast,
};

const INDEX: &str = "https://raw.githubusercontent.com/verstummter/sunbird-plugins/main/index.json";
/// The newest version the user was told about.
const TOLD: &str = "update-told";

pub async fn check(name: &str, title: &str) {
   let request = Request {
      method:  Method::Get,
      url:     INDEX.to_owned(),
      headers: Vec::new(),
      body:    None,
   };
   let Ok(response) = fetch(request).await else {
      return;
   };
   let Some(index) = std::str::from_utf8(&response.body).ok().and_then(Value::parse) else {
      return;
   };
   let Some(listed) = index
      .items()
      .iter()
      .find(|entry| entry.get("name").and_then(|name| name.text()).as_deref() == Some(name))
      .and_then(|entry| entry.get("version")?.text())
      .filter(|listed| newer(listed, env!("CARGO_PKG_VERSION")))
   else {
      return;
   };
   // `newer` only passes digits and dots, so quoting makes it JSON.
   let told = format!("\"{listed}\"");
   if storage::get(TOLD).as_deref() == Some(told.as_str()) {
      return;
   }
   let _ = storage::set(TOLD, &told);
   toast(&format!(
      "{title} {listed} is out. To update, add the verstummter/sunbird-plugins repository in \
       Settings → Sunbird."
   ));
}

fn newer(listed: &str, running: &str) -> bool {
   let parts = |version: &str| -> Option<Vec<u32>> {
      version.split('.').map(|part| part.parse().ok()).collect()
   };
   matches!((parts(listed), parts(running)), (Some(listed), Some(running)) if listed > running)
}
