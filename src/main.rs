use axum::extract::State;
use axum::{Json, Router, extract::Query, routing::{get, post}}; // import from axum: Json (response), Router (doors), get (GET request)
use serde::{Deserialize, Serialize}; // import from serde: CSV -> Zone and Zone -> JSON
use std::error::Error;
use std::sync::Arc;
use tower_http::services::ServeDir; // serves files from a folder (our map UI in static/)

#[derive(Deserialize, Serialize, Clone)] // auto-generate code: CSV row -> Zone, Zone -> JSON
struct Zone {
    zone: String,
    first_hour: f64,
    next_hour: f64,
    min_fee: f64,
    // paid hours; Option because a cell can be empty (A-D are free on Sunday)
    weekday_start: Option<u32>,
    weekday_end: Option<u32>,
    sat_start: Option<u32>,
    sat_end: Option<u32>,
    sun_start: Option<u32>,
    sun_end: Option<u32>,
}

#[derive(Deserialize)]
struct NearbyQuery {
    from: String,
    max_km: f64,



}

#[derive(Serialize)]
struct NearbyItem{
    neighborhood: String,
    zone: String,
    lat: f64,
    lon: f64,
    price_per_hour: f64,
    next_hour_price: f64, // price of every hour after the first
    distance_km: f64,


}


#[derive(Deserialize,Serialize,Clone)]
struct Neighborhood {
    neighborhood: String,
    zone: String,
    lat: f64,
    lon: f64,
}

struct AppState{ //shared data for all handlers: Router accepts only ONE state.
    zones: Vec<Zone>,// we put both lists in one box
    neighborhoods:Vec<Neighborhood>,
}

#[derive(Deserialize)]
struct CheapestQuery {
    hours: f64, // URL'deki ?hours=3 // from out of the program that's why deserialize
}

#[derive(Serialize)]
struct CheapestResponse {
    // it 's our response we filled that's why it goes back as a serialize format
    zone: String,
    hours: f64,
    total_price: f64,
}
// POST /ask body: the question, plus the user's GPS position if location is on
#[derive(Deserialize)]
struct AskRequest {
    question: String,
    lat: Option<f64>,
    lon: Option<f64>,
}

#[derive(Serialize)]
struct AskResponse {
    answer: String,
}

impl Zone {
    fn info(&self) {
        println!(
            "Zone {}: {} EUR first hour, {} EUR next hours",
            self.zone, self.first_hour, self.next_hour
        );
    }

    fn price_for(&self, hours: f64) -> f64 {
        self.first_hour + ((hours - 1.0) * self.next_hour) // last line without ; = return
    }
}

fn load_zones(path: &str) -> Result<Vec<Zone>, Box<dyn Error>> {
    // gives a list or an error
    let mut reader = csv::Reader::from_path(path)?; // reader is like a scanner; ? because the file may not exist
    let mut zones = Vec::new(); // create a new empty list

    for row in reader.deserialize() {
        let zone: Zone = row?; // ? because a row may be broken if it's not row it would throw error bc of Result<Vec<Zone>, Box<dyn Error>> 
        zones.push(zone);
    }

    Ok(zones)
}

fn neighborhood_zones(path: &str) -> Result<Vec<Neighborhood>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let mut n_zones = Vec::new();
    for row in reader.deserialize() {
        let zone: Neighborhood = row?;
        n_zones.push(zone);
    }

    Ok(n_zones)
}

fn find_cheapest(zones: &Vec<Zone>, hours: f64) -> &Zone {
    // <> is a tag: a list of Zones
    let mut cheapest = &zones[0]; // start: assume the first one is the cheapest for comparing

    for zone in zones {
        if zone.price_for(hours) < cheapest.price_for(hours) {
            cheapest = zone; // new leader, not final yet
        }
    }
    cheapest // loop finished = champion
}

// distance between two points on Earth, in km (Haversine formula)
fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0; // Earth's radius in km
    let d_lat = (lat2 - lat1).to_radians();
    let d_lon = (lon2 - lon1).to_radians();
    let a = (d_lat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

// same search as find_price, but returns the price of each next hour
fn find_next_price(zones: &Vec<Zone>, letter: &str) -> f64 {
    for z in zones {
        if z.zone == letter {
            return z.next_hour;
        }
    }
    0.0 // free zones are not in zones.csv
}

fn find_price(zones: &Vec<Zone>, letter: &str) -> f64 {
    for z in zones {
        if z.zone == letter{
            return z.first_hour;          // that zone's first hour price
        }
    }
    0.0                              // loop is done we couldn't find 
}

// "paid 8:00-20:00" or "free all day"
fn hours(start: Option<u32>, end: Option<u32>) -> String {
    match (start, end) {
        (Some(s), Some(e)) => format!("paid {}:00-{}:00", s, e),
        _ => "free all day".to_string(),
    }
}

// our data as plain text for the model: zones, prices, hours, neighborhoods
fn zones_context(state: &AppState) -> String {
    let mut text = String::from("ZONES:\n");
    for z in &state.zones {
        text.push_str(&format!(
            "Zone {}: first hour {} EUR, each next hour {} EUR. Weekdays {}, Saturday {}, Sunday {}.\n",
            z.zone,
            z.first_hour,
            z.next_hour,
            hours(z.weekday_start, z.weekday_end),
            hours(z.sat_start, z.sat_end),
            hours(z.sun_start, z.sun_end)
        ));
    }
    text.push_str("NEIGHBORHOODS:\n");
    for n in &state.neighborhoods {
        text.push_str(&format!("{} is in zone {}.\n", n.neighborhood, n.zone));
    }
    text
}

fn find_neighborhood(list: &Vec<Neighborhood>, name: &str) -> Option<Neighborhood> {
    for n in list {
        if n.neighborhood == name {
            return Some(n.clone());   // found: a copy of that neighborhood
        }
    }
    None                              // not found
}

// endpoint: GET /zones
async fn list_zones(State(state): State<Arc<AppState>>) -> Json<Vec<Zone>> {
    Json(state.zones.clone()) // send a COPY of the shared list (needs Clone)
}

async fn cheapest_zone(
    State(state): State<Arc<AppState>>, // the shared list (no CSV)
    Query(query): Query<CheapestQuery>,
) -> Json<CheapestResponse> {
    let best = find_cheapest(&state.zones,query.hours); // the hours from URL

    Json(CheapestResponse {
        zone: best.zone.clone(), // make copy the cheapest one
        hours: query.hours,
        total_price: best.price_for(query.hours), // ipucu: best'in hangi metodu toplam fiyatı veriyordu?
    })
}

// endpoint: GET /health
async fn health() -> &'static str {
    "ok"
}

async fn list_neighborhoods(State(state): State<Arc<AppState>>) -> Json<Vec<Neighborhood>> {
    Json(state.neighborhoods.clone())
}

// GET /nearby?from=Teika&max_km=2: every neighborhood within max_km,
// cheapest first (same price: closer first)
async fn nearby(
    State(state): State<Arc<AppState>>,
    Query(query): Query<NearbyQuery>,
) -> Json<Vec<NearbyItem>> {
    // 1. find the starting neighborhood; unknown name -> empty list
    let start = match find_neighborhood(&state.neighborhoods, &query.from) {
        Some(n) => n,
        None => return Json(Vec::new()),
    };

    // 2-4. for every neighborhood: distance, filter, price
    let mut results = Vec::new();
    for n in &state.neighborhoods {
        let d = distance_km(start.lat, start.lon, n.lat, n.lon);
        if d <= query.max_km {
            results.push(NearbyItem {
                neighborhood: n.neighborhood.clone(),
                zone: n.zone.clone(),
                lat: n.lat,
                lon: n.lon,
                price_per_hour: find_price(&state.zones, &n.zone),
                next_hour_price: find_next_price(&state.zones, &n.zone),
                distance_km: d,
            });
        }
    }

    // 5. sort: cheapest first, and if the price is the same, closer first
    results.sort_by(|a, b| {
        a.price_per_hour
            .partial_cmp(&b.price_per_hour)
            .unwrap()
            .then(a.distance_km.partial_cmp(&b.distance_km).unwrap())
    });

    Json(results)
}



// sends the question + our data to Groq, returns the answer text
// (errors come back as Err(message), so the user sees what went wrong)
async fn ask_groq(question: &str, context: &str) -> Result<String, String> {
    let key = std::env::var("GROQ_API_KEY").map_err(|_| "GROQ_API_KEY is missing in .env".to_string())?;
    let system = format!(
        "You are the assistant of Riga Parking, a map app for street parking in Riga, Latvia. \
         Answer ONLY from the data below. If a street or place is not in the data, say you don't know its zone \
         and ask which neighborhood it is in. Answer in 2-3 short sentences, plain text, no markdown.\n\n{}",
        context
    );
    let body = serde_json::json!({
        "model": "openai/gpt-oss-120b",
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": question }
        ]
    });
    let res: serde_json::Value = reqwest::Client::new()
        .post("https://api.groq.com/openai/v1/chat/completions")
        .bearer_auth(key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Could not reach Groq: {}", e))?
        .json()
        .await
        .map_err(|e| format!("Groq sent something that is not JSON: {}", e))?;

    // Groq answers with either choices[0].message.content or error.message
    match res["choices"][0]["message"]["content"].as_str() {
        Some(text) => Ok(text.to_string()),
        None => Err(format!(
            "Groq error: {}",
            res["error"]["message"].as_str().unwrap_or("unknown error")
        )),
    }
}

// endpoint: POST /ask  {"question": "...", "lat": .., "lon": ..} -> {"answer": "..."}
async fn ask(
    State(state): State<Arc<AppState>>,
    Json(body): Json<AskRequest>, // Json must be the last parameter
) -> Json<AskResponse> {
    let mut context = zones_context(&state);

    // GPS on: Rust computes the distances, the model only reads them
    match (body.lat, body.lon) {
        (Some(lat), Some(lon)) => {
            context.push_str("DISTANCES FROM THE USER (straight line):\n");
            for n in &state.neighborhoods {
                let d = distance_km(lat, lon, n.lat, n.lon);
                context.push_str(&format!("{}: {:.1} km\n", n.neighborhood, d));
            }
        }
        _ => context.push_str(
            "User location is unknown. If asked about distance, tell them to press 'Use my location'.\n",
        ),
    }

    let answer = match ask_groq(&body.question, &context).await {
        Ok(text) => text,
        Err(message) => {
            println!("/ask error: {}", message); // also show it in the cargo run terminal
            message
        }
    };
    Json(AskResponse { answer })
}

// ---------- SQLite: the same data as tables, so Groq can query it with SQL ----------

const DB_PATH: &str = "data/parking.db";

// build data/parking.db from the lists we already loaded (runs once at startup)
fn build_db(state: &AppState) -> Result<(), rusqlite::Error> {
    let _ = std::fs::remove_file(DB_PATH); // start fresh every time: the CSVs are the source of truth
    let db = rusqlite::Connection::open(DB_PATH)?;

    db.execute_batch(
        "CREATE TABLE zones (
            zone TEXT PRIMARY KEY,
            first_hour REAL, next_hour REAL, min_fee REAL,
            weekday_start INTEGER, weekday_end INTEGER,
            sat_start INTEGER, sat_end INTEGER,
            sun_start INTEGER, sun_end INTEGER
        );
        CREATE TABLE neighborhoods (
            neighborhood TEXT, zone TEXT, lat REAL, lon REAL
        );",
    )?;

    for z in &state.zones {
        db.execute(
            "INSERT INTO zones VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                z.zone, z.first_hour, z.next_hour, z.min_fee,
                z.weekday_start, z.weekday_end, z.sat_start, z.sat_end, z.sun_start, z.sun_end
            ],
        )?;
    }
    for n in &state.neighborhoods {
        db.execute(
            "INSERT INTO neighborhoods VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![n.neighborhood, n.zone, n.lat, n.lon],
        )?;
    }
    Ok(())
}

// run ONE read-only SELECT and return the rows as JSON objects
// (this is the function Groq will use as a tool in the next step)
fn run_sql(query: &str) -> Result<Vec<serde_json::Value>, String> {
    let q = query.trim().trim_end_matches(';');
    let lower = q.to_lowercase();
    if !(lower.starts_with("select") || lower.starts_with("with")) {
        return Err("Only SELECT queries are allowed".to_string());
    }
    if q.contains(';') {
        return Err("Only one query at a time".to_string());
    }

    // read-only connection: even a bad query cannot change or delete data
    let db = rusqlite::Connection::open_with_flags(DB_PATH, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    let mut stmt = db.prepare(q).map_err(|e| e.to_string())?;
    let columns: Vec<String> = stmt.column_names().map(|c| c.to_string()).collect();

    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let mut obj = serde_json::Map::new();
        for (i, name) in columns.iter().enumerate() {
            let value = match row.get_ref(i).map_err(|e| e.to_string())? {
                rusqlite::types::ValueRef::Null => serde_json::Value::Null,
                rusqlite::types::ValueRef::Integer(n) => serde_json::json!(n),
                rusqlite::types::ValueRef::Real(f) => serde_json::json!(f),
                rusqlite::types::ValueRef::Text(t) => serde_json::json!(String::from_utf8_lossy(t)),
                rusqlite::types::ValueRef::Blob(_) => serde_json::json!("<blob>"),
            };
            obj.insert(name.clone(), value);
        }
        out.push(serde_json::Value::Object(obj));
        if out.len() >= 200 {
            break; // never send huge results
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
struct SqlQuery {
    q: String,
}

// endpoint: GET /sql?q=SELECT ... (for trying queries in the browser)
async fn sql(Query(query): Query<SqlQuery>) -> Json<serde_json::Value> {
    match run_sql(&query.q) {
        Ok(rows) => Json(serde_json::json!({ "rows": rows })),
        Err(message) => Json(serde_json::json!({ "error": message })),
    }
}

#[tokio::main] // start the tokio engine
async fn main() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok(); // read .env -> GROQ_API_KEY becomes available
    let state = Arc::new(AppState {
    zones: load_zones("data/zones.csv")?,
    neighborhoods: neighborhood_zones("data/neighborhoods.csv")?,
});
println!("Loaded {} neighborhoods", state.neighborhoods.len());
    build_db(&state)?; // CSV -> data/parking.db (tables: zones, neighborhoods)
    println!("SQLite ready: {}", DB_PATH);



    let app = Router::new() // router means addres is opened for out when you have API endpoint without  .route you can not add endpoint
        .route("/zones", get(list_zones)) // open the /zones door
        .route("/cheapest", get(cheapest_zone)) // open /the cheapest door
        .route("/health", get(health)) // does server work ?
        .route("/neighborhoods", get(list_neighborhoods))// open /the neighborhods list
        .route("/nearby", get(nearby))
        .route("/ask", post(ask))
        .route("/sql", get(sql)) // try SQL: /sql?q=SELECT * FROM zones
        .fallback_service(ServeDir::new("static")) // any other address: look for a file in static/ (the map UI at /)
        .with_state(state); // give the shared shelf to all handers 

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?; // listen on port 3000
    println!("Server running on http://localhost:3000 (map UI at /)");
    axum::serve(listener, app).await?; // start the server and wait for requests

    Ok(())
}
