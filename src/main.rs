use axum::{Json, Router, extract::Query, routing::get}; // import from axum: Json (response), Router (doors), get (GET request)
use serde::{Deserialize, Serialize}; // import from serde: CSV -> Zone and Zone -> JSON
use std::error::Error;

#[derive(Deserialize, Serialize)] // auto-generate code: CSV row -> Zone, Zone -> JSON
struct Zone {
    zone: String,
    first_hour: f64,
    next_hour: f64,
    min_fee: f64,
}
#[derive(Deserialize)]
struct CheapestQuery {
    hours: f64, // URL'deki ?hours=3
}

#[derive(Serialize)]
struct CheapestResponse {
    zone: String,
    hours: f64,
    total_price: f64,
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
        let zone: Zone = row?; // ? because a row may be broken
        zones.push(zone);
    }

    Ok(zones)
}

fn find_cheapest(zones: &Vec<Zone>, hours: f64) -> &Zone {
    // <> is a tag: a list of Zones
    let mut cheapest = &zones[0]; // start: assume the first one is the cheapest

    for zone in zones {
        if zone.price_for(hours) < cheapest.price_for(hours) {
            cheapest = zone; // new leader, not final yet
        }
    }
    cheapest // loop finished = champion
}

// endpoint: GET /zones
async fn list_zones() -> Json<Vec<Zone>> {
    let zones = load_zones("data/zones.csv").unwrap(); // Ok -> take the value, Err -> crash (for now)
    Json(zones) // turn the list into JSON
}

async fn cheapest_zone(Query(query): Query<CheapestQuery>) -> Json<CheapestResponse> {
    let zones = load_zones("data/zones.csv").unwrap();
    let best = find_cheapest(&zones, query.hours);

    Json(CheapestResponse {
        zone: best.zone.clone(),
        hours: query.hours,
        total_price: best.price_for(query.hours),     // ipucu: best'in hangi metodu toplam fiyatı veriyordu?
    })
}
#[tokio::main] // start the tokio engine
async fn main() -> Result<(), Box<dyn Error>> {
    let app = Router::new()
        .route("/zones", get(list_zones))         // open the /zones door
        .route("/cheapest", get(cheapest_zone));  // open the /cheapest door

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?; // listen on port 3000
    println!("Server running on http://localhost:3000");
    axum::serve(listener, app).await?; // start the server and wait for requests

    Ok(())
}

    

