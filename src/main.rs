use axum::extract::State;
use axum::{Json, Router, extract::Query, routing::get}; // import from axum: Json (response), Router (doors), get (GET request)
use serde::{Deserialize, Serialize}; // import from serde: CSV -> Zone and Zone -> JSON
use std::error::Error;
use std::sync::Arc;

#[derive(Deserialize, Serialize, Clone)] // auto-generate code: CSV row -> Zone, Zone -> JSON
struct Zone {
    zone: String,
    first_hour: f64,
    next_hour: f64,
    min_fee: f64,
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

// endpoint: GET /zones
async fn list_zones(State(zones): State<Arc<Vec<Zone>>>) -> Json<Vec<Zone>> {
    Json(zones.to_vec()) // send a COPY of the shared list (needs Clone)
}

async fn cheapest_zone(
    State(zones): State<Arc<Vec<Zone>>>, // the shared list (no CSV)
    Query(query): Query<CheapestQuery>,
) -> Json<CheapestResponse> {
    let best = find_cheapest(&zones, query.hours); // the hours from URL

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


#[tokio::main] // start the tokio engine
async fn main() -> Result<(), Box<dyn Error>> {
    let zones = Arc::new(load_zones("data/zones.csv")?); // read the CSV ONCE, put it on shared shelf 

    let app = Router::new()
        .route("/zones", get(list_zones)) // open the /zones door
        .route("/cheapest", get(cheapest_zone)) // open /the cheapest door
        .route("/health",get(health))// does server work ?       
        .with_state(zones); // give the shared shelf to all handers 

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?; // listen on port 3000
    println!("Server running on http://localhost:3000");
    axum::serve(listener, app).await?; // start the server and wait for requests

    Ok(())
    

    
}
