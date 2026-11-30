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

fn main() {
    let d_zone = Zone {
        zone: String::from("D"),
        first_hour: 1.00,
        next_hour: 1.50,
        min_fee: 0.30,

    };

        let c_zone = Zone {
        zone: String::from("C"),
        first_hour: 1.50,
        next_hour: 2.00,
        min_fee: 0.40,
        };
        let r_zone = Zone {
        zone: String::from("R"),
        first_hour: 5.00,
        next_hour: 8.00,
        min_fee: 1.30,
    };

     let zones = vec![d_zone,c_zone,r_zone]; // rust try to find these variables if you dont have rust can not find them 

    for zone in &zones{ // barrow
        zone.info();
    }
        let mut cheapest= &zones[0]; // assume the first zone is the cheapest

        for zone in &zones{// for every zone works once 
            if zone.first_hour < cheapest.first_hour{ //comparision oaaf first hours 
                cheapest=zone; // cheapest so far 
           
            
            }
        }
         println!("The cheapest zone:");// need to write after loop
        cheapest.info();
    }

