# Riga Parking API

A Rust (Axum) API and map for street parking in Riga, Latvia. Pick a neighborhood to see the cheapest zones nearby, or ask a question in plain English: an LLM agent writes the SQL, the API runs it, and the answer comes from real data.

## Features

- **Nearby and cheapest:** every parking zone within a distance, sorted by price, then by distance
- **Full prices:** first hour and each next hour, plus paid hours for weekdays, Saturday and Sunday
- **Map UI** served by the API itself (Leaflet + OpenStreetMap), no separate frontend build
- **GPS and routes:** "Use my location", then a driving route to any zone with km and minutes, or open it in Google Maps
- **Ask in plain English:** an agent (Groq, `openai/gpt-oss-120b`) answers from our database by writing SQL with a `run_sql` tool

## Architecture

```mermaid
flowchart TD
    UI["Map UI<br/>static/index.html"] -->|GET /nearby, /zones ...| API["Rust API<br/>Axum + Tokio"]
    UI -->|"POST /ask {question, lat, lon}"| API
    API --> RAM["Arc&lt;AppState&gt;<br/>CSV loaded once at startup"]
    API -->|schema + run_sql tool| GROQ["Groq LLM"]
    GROQ -->|"tool call: SELECT ..."| API
    API -->|read-only query| DB[("SQLite<br/>data/parking.db")]
    RAM -->|built at startup| DB
```

- The CSV files in `data/` are the source of truth. At startup they are loaded into memory once (`Arc<AppState>`), and copied into a SQLite file.
- The GET endpoints answer from memory.
- `POST /ask` runs an agent loop with Groq that reads the SQLite tables with SQL.

## How text-to-SQL works

The model never sees the data, only the **schema** of two tables and one tool, `run_sql(query)`.

1. Rust sends Groq the question, the schema and the tool definition
2. Groq replies with a **tool call** that contains a `SELECT`
3. Rust runs it and sends back **only the resulting rows**. If the SQL fails, the error goes back so Groq can fix its query.
4. Groq writes the final answer (max 4 rounds)

Example, *"How much does 3 hours cost in Agenskalns?"*:

```sql
SELECT n.zone, z.first_hour, z.next_hour
FROM neighborhoods n
LEFT JOIN zones z ON n.zone = z.zone
WHERE n.neighborhood = 'Agenskalns';
```

→ `D | 1.0 | 1.5` → *"3 hours in Agenskalns (zone D) cost €4.00."*

**Safety:** the model writes the SQL, so Rust does not trust it.

| Layer | What it stops |
|---|---|
| Only `SELECT` / `WITH`, one statement | `DELETE FROM zones`, `SELECT 1; DROP TABLE zones` |
| Read-only SQLite connection | any write, even if a query gets past the first check |
| Max 200 rows | huge results sent back to the model |

Distances are computed in Rust (Haversine) from the user's GPS position and added to the prompt; the model only reads them.

## API

| Method | Path | What it returns |
|---|---|---|
| GET | `/zones` | All zones with prices and paid hours |
| GET | `/neighborhoods` | Neighborhoods with zone and coordinates |
| GET | `/nearby?from=Teika&max_km=2` | Zones within `max_km` of a neighborhood, cheapest first |
| GET | `/cheapest?hours=3` | Cheapest zone for that many hours |
| GET | `/health` | `ok` (for load balancers and Kubernetes probes) |
| POST | `/ask` | Agent answer and the SQL it wrote |
| GET | `/sql?q=SELECT ...` | Run a read-only query (development only) |

```bash
curl "http://localhost:3000/cheapest?hours=3"
# {"zone":"D","hours":3.0,"total_price":4.0}

curl "http://localhost:3000/nearby?from=Latgale&max_km=0.5"
# [{"neighborhood":"Latgale","zone":"C","lat":56.9409,"lon":24.1373,
#   "price_per_hour":1.5,"next_hour_price":2.0,"distance_km":0.0}]

curl -X POST http://localhost:3000/ask \
  -H "Content-Type: application/json" \
  -d '{"question": "Which zone is cheapest for 3 hours?"}'
# {"answer":"Zone D is the cheapest paid zone ...","sql":["SELECT ..."]}
```

## Run it locally

You need [Rust](https://www.rust-lang.org/tools/install) and a free [Groq API key](https://console.groq.com/keys) (only for `/ask`).

```bash
git clone https://github.com/ars1an-cod1/riga-parking-api
cd riga-parking-api
echo GROQ_API_KEY=your_key_here > .env
cargo run
```

Open http://localhost:3000. The first build takes a few minutes (SQLite is compiled in).

To see the SQL the agent writes: open the browser DevTools (F12) → Console, or open `http://localhost:3000/?debug=1` to show it on the answer card.

## Data and limits

- Prices and paid hours: [Rīgas satiksme parking zones](https://www.rigassatiksme.lv/en/services/parking-services/prepayment) (zones R, A, B, C, D). The seasonal V zone is not included.
- 11 neighborhoods, one point each. A street name the data does not know gets "I don't know its zone".
- Zone areas on the map are approximate circles, not the real zone borders.
- Distances are straight lines; routes come from the public OSRM demo server.

## Tech stack

Rust · Axum · Tokio · serde · csv · rusqlite · reqwest · tower-http · Leaflet · OpenStreetMap · Groq

## What's next

- **Run on Kubernetes:** package the API as a container, run several replicas behind a service with `/health` probes, and autoscale them under a load test
- **Real zone borders:** draw the actual Rīgas satiksme zone areas (GeoJSON) instead of approximate circles
