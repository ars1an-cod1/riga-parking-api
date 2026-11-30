use serde::Deserialize; // import Deserialize from the serde library
use std::error::Error;

#[derive(Deserialize)] // auto/ generate code to turn a CSV row into a Zone
struct Zone {
    zone: String,
    first_hour: f64,
    next_hour: f64,
    min_fee: f64,
}

impl Zone {
    fn info(&self) {
        println!(
            "Zone {}: {} EUR first hour, {} EUR next hours",
            self.zone, self.first_hour, self.next_hour
        );
    }

    fn price_for(&self, hours: f64) -> f64 {
        let price = self.first_hour + ((hours - 1.0) * self.next_hour);

        return price;
    }
}

fn load_zones(path: &str) -> Result<Vec<Zone>, Box<dyn Error>> {
    // give list or error
    let mut reader = csv::Reader::from_path(path)?; // ← call from path //reader is scanner // we dont know yet is there oath thats why ? 
    let mut zones = Vec::new(); // create new list 

    for row in reader.deserialize() {
        let zone: Zone = row?;
        zones.push(zone);
    }

    Ok(zones)
}

fn find_cheapest(zones: &Vec<Zone>, hours: f64) -> &Zone {
    //<> means tag like a zones list
    let mut cheapest = &zones[0];

    for zone in zones {
        if zone.price_for(hours) < cheapest.price_for(hours) {
            cheapest = zone;
        }
    }
    cheapest
}

fn main() -> Result<(), Box<dyn Error>> {
    let zones = load_zones("data/zones.csv")?;

    for zone in &zones {
        zone.info();
    }

    let cheapest = find_cheapest(&zones, 3.0);
    println!("Cheapest for 3 hours:");
    cheapest.info();
    Ok(())
}
