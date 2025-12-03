use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use ureq::{Agent, Error as UreqError};

#[derive(Serialize, Deserialize)]
struct SavedData {
    items: HashSet<String>,
}

fn compare_and_save(
    new_items: &HashSet<String>,
    file_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let previous_items: HashSet<String> = if let Ok(data) = fs::read_to_string(file_path) {
        let saved: SavedData = serde_json::from_str(&data)?;
        saved.items
    } else {
        HashSet::new()
    };

    let new_only: HashSet<_> = new_items.difference(&previous_items).collect();

    if !new_only.is_empty() {
        println!("New items found:");
        for item in &new_only {
            println!("{}", item);
        }
    } else {
        println!("No new items found.");
    }

    let saved = SavedData {
        items: new_items.clone(),
    };
    fs::write(file_path, serde_json::to_string(&saved)?)?;

    Ok(())
}

fn scrape_pages(
    webpages: &[&str],
    agent: Arc<Agent>,
) -> Result<HashSet<String>, Box<dyn std::error::Error>> {
    let mut handles: Vec<thread::JoinHandle<Result<HashSet<String>, UreqError>>> = Vec::new();

    for &web_page in webpages {
        let agent_thread = agent.clone();
        let url = web_page.to_string();

        let handle = thread::spawn(move || {
            let web_body = agent_thread.get(&url).call()?.into_string()?;
            let doc = Html::parse_document(&web_body);
            let selector =
                Selector::parse("h2.card-title.text-light.fs-6.m-0").expect("Invalid CSS selector");

            let mut items = HashSet::new();
            for element in doc.select(&selector) {
                let text = element.text().collect::<String>();
                items.insert(text);
            }
            Ok(items)
        });

        handles.push(handle);
    }

    let mut all_items = HashSet::new();
    for handle in handles {
        let items = handle.join().unwrap()?;
        all_items.extend(items);
    }

    Ok(all_items)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let webpages = vec![
        "https://ww4.fmovies.co/movies/",
        "https://ww4.fmovies.co/tv-series/",
    ];

    let agent = Arc::new(Agent::new());

    loop {
        let now = Instant::now();
        println!("Starting scrape at {:?}", now);

        match scrape_pages(&webpages, agent.clone()) {
            Ok(items) => {
                compare_and_save(&items, "previous_items.json")?;
            }
            Err(e) => eprintln!("Error during scrape: {}", e),
        }

        println!("Scrape finished in {:.2?}", now.elapsed());
        println!("Waiting 10 minutes until next run...\n");

        thread::sleep(Duration::from_secs(10 * 60)); // 10 minutes
    }
}
