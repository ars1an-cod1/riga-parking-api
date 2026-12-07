use axum::extract::State;
use axum::{Json, Router, extract::Query, routing::get}; // import from axum: Json (response), Router (doors), get (GET request)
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



#[tokio::main] // start the tokio engine
async fn main() -> Result<(), Box<dyn Error>> {
    let state = Arc::new(AppState {
    zones: load_zones("data/zones.csv")?,
    neighborhoods: neighborhood_zones("data/neighborhoods.csv")?,
});
println!("Loaded {} neighborhoods", state.neighborhoods.len());



    let app = Router::new() // router means addres is opened for out when you have API endpoint without  .route you can not add endpoint
        .route("/zones", get(list_zones)) // open the /zones door
        .route("/cheapest", get(cheapest_zone)) // open /the cheapest door
        .route("/health", get(health)) // does server work ?
        .route("/neighborhoods", get(list_neighborhoods))// open /the neighborhods list
        .route("/nearby", get(nearby))
        .fallback_service(ServeDir::new("static")) // any other address: look for a file in static/ (the map UI at /)
        .with_state(state); // give the shared shelf to all handers 

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?; // listen on port 3000
    println!("Server running on http://localhost:3000 (map UI at /)");
    axum::serve(listener, app).await?; // start the server and wait for requests

    Ok(())
}
