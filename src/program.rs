//! The 2026 IQOS mystery-shopping program: checklist, weights, months and photo slots.
//! Index order of `QUESTIONS` is part of the payload format, so new items go at the end.

use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Pillar {
    Age,
    Store,
    Coach,
    Program,
}

pub struct Question {
    pub key: &'static str,
    pub pillar: Pillar,
    pub short: &'static str,
    pub sig: &'static [&'static str],
    pub q: &'static str,
    /// Asked only from September 2026 on; older reports have no column for it.
    pub opt: bool,
}

const fn item(
    key: &'static str,
    pillar: Pillar,
    short: &'static str,
    sig: &'static [&'static str],
    q: &'static str,
    opt: bool,
) -> Question {
    Question {
        key,
        pillar,
        short,
        sig,
        q,
        opt,
    }
}

use Pillar::{Age, Coach, Program, Store};

pub static QUESTIONS: [Question; 30] = [
    item(
        "cek_id",
        Age,
        "ID check",
        &["apakah coach melakukan cek id"],
        "Did the coach check the customer's ID?",
        false,
    ),
    item(
        "display",
        Store,
        "Product display",
        &["product display terupdate"],
        "Is the product display up to date and correct?",
        false,
    ),
    item(
        "kebersihan",
        Store,
        "Clean & tidy store",
        &["lantai bersih"],
        "Is the floor clean and the furniture neat?",
        false,
    ),
    item(
        "wall",
        Store,
        "Wall branding",
        &["wall branding sudah sesuai"],
        "Does the wall branding follow the guideline?",
        false,
    ),
    item(
        "seragam",
        Store,
        "Staff uniform",
        &["seragam"],
        "Are all staff wearing the full uniform and attributes?",
        false,
    ),
    item(
        "tentcard",
        Store,
        "21+ tent card",
        &["tent card 21+ terpasang"],
        "Is the 21+ tent card placed correctly?",
        false,
    ),
    item(
        "gcp",
        Store,
        "GCP installed",
        &["gcp sudah terpasang"],
        "Is the GCP installed correctly?",
        false,
    ),
    item(
        "welcoming",
        Coach,
        "Greets within 3 sec",
        &["3 detik pertama", "menyambut kedatangan"],
        "Did the coach greet the customer within the first 3 seconds?",
        false,
    ),
    item(
        "nama_coach",
        Coach,
        "Coach gives name",
        &["coach memperkenalkan nama"],
        "Did the coach introduce themselves by name?",
        false,
    ),
    item(
        "nama_konsumen",
        Coach,
        "Uses customer name",
        &["menanyakan nama konsumen"],
        "Did the coach ask for and use the customer's name?",
        false,
    ),
    item(
        "sikap",
        Coach,
        "Friendly manner",
        &["senyum, ramah"],
        "Was the coach smiling, friendly, enthusiastic and polite?",
        false,
    ),
    item(
        "status_perokok",
        Coach,
        "Asks smoking status",
        &["status perokok"],
        "Did the coach ask whether the customer smokes or uses other nicotine?",
        false,
    ),
    item(
        "motivasi",
        Coach,
        "Explores motivation",
        &["menggali motivasi"],
        "Did the coach explore the customer's motivation to switch?",
        false,
    ),
    item(
        "demo",
        Coach,
        "Guided trial",
        &["product demonstrasi"],
        "Did the coach offer a product demonstration (guided trial)?",
        false,
    ),
    item(
        "knowledge",
        Coach,
        "Product knowledge",
        &["menjelaskan product knowledge"],
        "Could the coach explain the product clearly?",
        false,
    ),
    item(
        "mirroring",
        Coach,
        "Mirroring",
        &["mirroring"],
        "Did the coach mirror the customer during the demonstration?",
        false,
    ),
    item(
        "sains",
        Coach,
        "Science facts",
        &["fakta sains"],
        "Did the coach share science facts about IQOS / VEEV / ZYN?",
        false,
    ),
    item(
        "variant",
        Coach,
        "Consumable variants",
        &["variant consumables"],
        "Did the coach explain consumable variants that fit the customer's preference?",
        false,
    ),
    item(
        "sfp",
        Coach,
        "Benefits of switching",
        &["benefit beralih ke sfp"],
        "Did the coach explain the benefits of switching to smoke-free products?",
        false,
    ),
    item(
        "channel_beli",
        Coach,
        "Where to buy",
        &["channel-channel pembelian"],
        "Did the coach explain the IQOS purchase channels?",
        false,
    ),
    item(
        "sosmed",
        Coach,
        "Social media",
        &["social media iqos"],
        "Did the coach mention IQOS Indonesia social media?",
        false,
    ),
    item(
        "closing",
        Coach,
        "Thanks & goodbye",
        &["salam perpisahan"],
        "Did the coach thank the customer and say goodbye?",
        false,
    ),
    item(
        "produk_baru",
        Program,
        "New product or variant",
        &["memperkenalkan product baru", "memperkenalkan varian baru"],
        "Did the coach introduce a new product or variant (TEREA, BLENDS, VEEV)?",
        true,
    ),
    item(
        "survey",
        Program,
        "Survey invitation",
        &["survey engagement"],
        "Did the coach invite the customer to the engagement survey? (Sep 2026 form)",
        true,
    ),
    item(
        "xp",
        Program,
        "Explains XP program",
        &[
            "apakah coach menjelaskan program xp",
            "menjelaskan program promo untuk member",
        ],
        "Did the coach explain the XP member promo program?",
        true,
    ),
    item(
        "xp_sop",
        Program,
        "XP pitch per SOP",
        &["program xp sesuai"],
        "Did the coach present the XP program according to the SOP? (Sep 2026 form)",
        true,
    ),
    item(
        "survey_voucher",
        Program,
        "Survey for voucher",
        &["mengisi survei", "pelanggan harus mengisi"],
        "Did the coach explain that members fill in a survey to get the promo or voucher? (from Oct 2026)",
        true,
    ),
    item(
        "siap_melayani",
        Program,
        "Ready to serve",
        &["terlihat siap melayani"],
        "Did the coach look ready to serve, with no personal activity disrupting work? (from Dec 2026)",
        true,
    ),
    item(
        "cek_stok",
        Program,
        "Checks stock / offers alternative",
        &["ketersediaan stok"],
        "Did the coach check stock of the requested variant and offer an alternative if it was unavailable? (from Dec 2026)",
        true,
    ),
    item(
        "membership",
        Program,
        "Validates membership",
        &["memvalidasi status membership", "status membership"],
        "Did the coach ask about or validate the customer's membership status before the transaction? (from Dec 2026)",
        true,
    ),
];

pub const SIG_PRODUK: &[&str] = &["product apa saja", "varian baru apa yang diperkenalkan"];
pub const SIG_XPHOW: &[&str] = &[
    "bagaimana coach menjelaskan program xp",
    "bagaimana coach menjelaskan promo",
];
pub const SIG_TRAFFIC: &[&str] = &["bagaimana traffic pengunjung"];
pub const SIG_JELAS: &[&str] = &["seberapa jelas"];
pub const SIG_PUAS: &[&str] = &["seberapa puas"];
pub const SIG_PUASTX: &[&str] = &["tingkat kepuasan pelayanan"];

#[derive(Clone, Copy, Serialize)]
pub struct Weights {
    pub age: f64,
    pub store: f64,
    pub coach: f64,
}

pub const WEIGHTS: Weights = Weights {
    age: 0.20,
    store: 0.30,
    coach: 0.50,
};

pub struct PhotoSlot {
    pub label: &'static str,
    pub sig: &'static str,
}

pub const PHOTO_SLOTS: [PhotoSlot; 6] = [
    PhotoSlot {
        label: "Store overview",
        sig: "foto keseluruhan store",
    },
    PhotoSlot {
        label: "Coach on duty",
        sig: "foto coach yang melayani",
    },
    PhotoSlot {
        label: "Wall branding",
        sig: "foto wall branding",
    },
    PhotoSlot {
        label: "Product display",
        sig: "foto product display",
    },
    PhotoSlot {
        label: "21+ tent card",
        sig: "foto tent card 21",
    },
    PhotoSlot {
        label: "GCP",
        sig: "foto gcp",
    },
];

pub struct Month {
    pub key: &'static str,
    pub label: &'static str,
    pub tracker: &'static str,
    pub report: &'static str,
    pub modul: &'static str,
}

const fn month(
    key: &'static str,
    label: &'static str,
    tracker: &'static str,
    report: &'static str,
    modul: &'static str,
) -> Month {
    Month {
        key,
        label,
        tracker,
        report,
        modul,
    }
}

/// Sheet names may be cut at 31 characters; `sheets::resolve` matches on prefixes.
pub static MONTHS: [Month; 11] = [
    month(
        "2026-02",
        "Feb",
        "Tracker Full Journey Feb 2026",
        "Report MS Full Journey Feb 2026",
        "Full Journey",
    ),
    month(
        "2026-03",
        "Mar",
        "Tracker Full Journey Mar 2026",
        "Report MS Full Journey Mar 2026",
        "Full Journey",
    ),
    month(
        "2026-04",
        "Apr",
        "Tracker Full Journey April 2026",
        "Report MS Full Journey April 20",
        "Full Journey",
    ),
    month(
        "2026-05",
        "May",
        "Tracker YAP May 2026",
        "Report MS YAP May 2026",
        "YAP",
    ),
    month(
        "2026-06",
        "Jun",
        "Tracker Full Journey June 2026",
        "Report MS Full Journey June 202",
        "Full Journey",
    ),
    month(
        "2026-07",
        "Jul",
        "Tracker Full Journey July 2026",
        "Report MS Full Journey July 202",
        "Full Journey",
    ),
    month(
        "2026-08",
        "Aug",
        "Tracker Full Journey August 2026",
        "Report MS Full Journey August 2026",
        "Full Journey",
    ),
    month(
        "2026-09",
        "Sep",
        "Tracker Full Journey September 2026",
        "Report MS Full Journey September 2026",
        "Full Journey",
    ),
    month(
        "2026-10",
        "Oct",
        "Tracker Full Journey October 2026",
        "Report MS Full Journey October 2026",
        "Full Journey",
    ),
    month(
        "2026-11",
        "Nov",
        "Tracker Full Journey November 2026",
        "Report MS Full Journey November 2026",
        "Full Journey",
    ),
    month(
        "2026-12",
        "Dec",
        "Tracker Full Journey December 2026",
        "Report MS Full Journey December 2026",
        "Full Journey",
    ),
];

pub fn month_label(index: usize) -> String {
    MONTHS
        .get(index)
        .map(|m| format!("{} {}", m.label, &m.key[..4]))
        .unwrap_or_default()
}

pub fn pillar_keys(pillar: Pillar) -> Vec<usize> {
    QUESTIONS
        .iter()
        .enumerate()
        .filter(|(_, q)| q.pillar == pillar)
        .map(|(i, _)| i)
        .collect()
}

/// Yes share of one pillar, `None` when nothing in it was answered.
pub fn pillar_score(answers: &[i8], pillar: Pillar) -> Option<f64> {
    let (mut yes, mut n) = (0.0, 0.0);
    for (i, q) in QUESTIONS.iter().enumerate() {
        if q.pillar != pillar {
            continue;
        }
        match answers.get(i) {
            Some(1) => {
                yes += 1.0;
                n += 1.0;
            }
            Some(0) => n += 1.0,
            _ => {}
        }
    }
    (n > 0.0).then(|| yes / n)
}

#[derive(Clone, Copy, Default, Serialize)]
pub struct VisitScore {
    pub age: Option<f64>,
    pub store: Option<f64>,
    pub coach: Option<f64>,
    pub program: Option<f64>,
    pub total: Option<f64>,
}

pub fn visit_score(answers: &[i8]) -> VisitScore {
    let age = pillar_score(answers, Age);
    let store = pillar_score(answers, Store);
    let coach = pillar_score(answers, Coach);
    let (mut total, mut weight) = (0.0, 0.0);
    for (score, w) in [(age, WEIGHTS.age), (store, WEIGHTS.store), (coach, WEIGHTS.coach)] {
        if let Some(score) = score {
            total += w * score;
            weight += w;
        }
    }
    VisitScore {
        age,
        store,
        coach,
        program: pillar_score(answers, Program),
        total: (weight > 0.0).then(|| total / weight),
    }
}

/// Parses an answer string of `'1'`, `'0'` and `'-'` into scores.
pub fn answers_from_str(answers: &str) -> Vec<i8> {
    answers
        .chars()
        .map(|c| match c {
            '1' => 1,
            '0' => 0,
            _ => -1,
        })
        .collect()
}

const URL_PREFIXES: [&str; 4] = [
    "https://management.staffincsuite.co/file-viewer?file_url=https://file.kerjaan.co.id/v1/sessions/files/",
    "https://file.kerjaan.co.id/v1/sessions/files/",
    "https://management.staffincsuite.co/file-viewer?file_url=",
    "",
];

/// Shortens a StaffInc photo URL to a one-digit prefix code plus the rest.
pub fn pack_url(url: &str) -> String {
    let url = url.trim();
    if url.is_empty() {
        return String::new();
    }
    for (i, prefix) in URL_PREFIXES.iter().take(3).enumerate() {
        if let Some(rest) = url.strip_prefix(prefix) {
            return format!("{i}{rest}");
        }
    }
    format!("9{url}")
}

pub fn unpack_url(packed: &str) -> String {
    let mut chars = packed.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let prefix = first
        .to_digit(10)
        .and_then(|d| URL_PREFIXES.get(d as usize))
        .copied()
        .unwrap_or("");
    format!("{prefix}{}", chars.as_str())
}

pub const URL_PREFIX_LIST: [&str; 4] = URL_PREFIXES;
