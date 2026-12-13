// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Converts the official trade site's static data (EN + RU) into the compact TSV
//! tables bundled in `data/trade/`.
//!
//! Fetch the inputs once (public, no login; identify yourself with the User-Agent):
//!
//! ```sh
//! UA="Valtrix/0.1 (contact: https://github.com/dvxzr/poe2-valtrix)"
//! for h in www ru; do for k in stats filters; do
//!   curl -s -A "$UA" -o ${k}_$h.json https://$h.pathofexile.com/api/trade2/data/$k
//! done; done
//! cargo run -p valtrix-poe-data --example gen_trade_data -- <dir with the json files>
//! ```

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;

const LANGS: [&str; 2] = ["www", "ru"];

fn load(dir: &Path, kind: &str, lang: &str) -> Value {
    let path = dir.join(format!("{kind}_{lang}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let v: Value = serde_json::from_str(&text).expect("valid json");
    v["result"].clone()
}

fn esc(s: &str) -> String {
    s.replace('\t', " ").replace('\n', "\\n")
}

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("usage: gen_trade_data <dir>"));
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/trade");
    std::fs::create_dir_all(&out).unwrap();

    // ---- stats: one line per (stat number, en, ru) with the categories it appears in.
    let [en, ru] = LANGS.map(|l| load(&dir, "stats", l));
    let mut ru_text: HashMap<String, String> = HashMap::new();
    for cat in ru.as_array().unwrap() {
        for e in cat["entries"].as_array().unwrap() {
            ru_text.insert(e["id"].as_str().unwrap().into(), e["text"].as_str().unwrap().into());
        }
    }
    // key: (number, en, ru) -> categories
    let mut stats: BTreeMap<(String, String, String), Vec<String>> = BTreeMap::new();
    let mut order: Vec<(String, String, String)> = Vec::new();
    for cat in en.as_array().unwrap() {
        let cat_id = cat["id"].as_str().unwrap();
        if matches!(cat_id, "sanctum" | "skill") {
            continue;
        }
        for e in cat["entries"].as_array().unwrap() {
            let id = e["id"].as_str().unwrap();
            let Some((c, number)) = id.split_once('.') else {
                continue;
            };
            let en_t = e["text"].as_str().unwrap().to_owned();
            let ru_t = ru_text.get(id).cloned().unwrap_or_else(|| en_t.clone());
            let key = (number.to_owned(), en_t, ru_t);
            let cats = stats.entry(key.clone()).or_insert_with(|| {
                order.push(key.clone());
                Vec::new()
            });
            cats.push(c.to_owned());
        }
    }
    let mut s = String::from("# stat\tcategories\ten\tru\n");
    for key in &order {
        let cats = &stats[key];
        writeln!(s, "{}\t{}\t{}\t{}", key.0, cats.join(","), esc(&key.1), esc(&key.2)).unwrap();
    }
    std::fs::write(out.join("stats.tsv"), &s).unwrap();
    println!("stats.tsv: {} lines, {} KiB", order.len(), s.len() / 1024);

    // Base types and unique names are *not* translated: the trade site lists them in
    // per-language order (uniques sorted by localized name, bases reordered), so there
    // is no reliable key to pair them. They stay as the game wrote them.

    // ---- categories (labels for item classes) from the filter definitions.
    let [fen, fru] = LANGS.map(|l| load(&dir, "filters", l));
    let options = |v: &Value| -> Vec<(String, String)> {
        v.as_array()
            .unwrap()
            .iter()
            .filter(|g| g["id"] == "type_filters")
            .flat_map(|g| g["filters"].as_array().unwrap().iter())
            .filter(|f| f["id"] == "category")
            .flat_map(|f| f["option"]["options"].as_array().unwrap().iter())
            .filter_map(|o| Some((o["id"].as_str()?.to_owned(), o["text"].as_str()?.to_owned())))
            .collect()
    };
    let ru_cat: HashMap<_, _> = options(&fru).into_iter().collect();
    let mut c = String::from("# category\ten\tru\n");
    for (id, en) in options(&fen) {
        let ru = ru_cat.get(&id).cloned().unwrap_or_else(|| en.clone());
        writeln!(c, "{id}\t{en}\t{ru}").unwrap();
    }
    std::fs::write(out.join("categories.tsv"), &c).unwrap();
    println!("categories.tsv written");
}
