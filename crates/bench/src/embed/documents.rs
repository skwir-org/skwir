//! `skwir-bench documents`: whether a search by meaning finds documents by
//! their text (ADR-094, text by meaning), with the model pack the
//! `semantic` plugin offers (`meaning::pack`, the bench's copy).
//!
//! A made-up set of text documents, each about one of the embed bench's
//! concepts whose files hold text (documents, sheets, slides), written in
//! a language its files are named in (`generate`'s rule: French alone,
//! English alone or both), among documents about nothing asked. A
//! document's text is a letter's small talk (sentences that name no
//! concept), its concept said in a sentence or a subject line: several
//! times where the document is about it ("focused"), once deep in a longer
//! text where it is only mentioned ("passing"). Half of a concept's
//! documents are named by it as the embed bench names files, the other half
//! by a name that says nothing (`scan0042.txt`, `Untitled 3.md`). The
//! documents about nothing are written alike, their subjects made-up words.
//!
//! Asked by the embed bench's questions of these concepts (a paraphrase
//! where the documents are in the question's language, a translation where
//! they are all in the other), each document ranked by:
//! - its name alone (the names index: `chunk::of_path`);
//! - its passages alone (`chunk::passages` of its text, within `--cap`
//!   KiB), a document at its best passage's score;
//! - the two merged, a document at the better of its two scores;
//! - the two merged by their ranks (reciprocal-rank fusion): their scores
//!   are not of one scale.
//!
//! For each: hit at 10, precision at 10 and reciprocal rank of the first
//! (the embed bench's), and how many of the concept's documents are among
//! the first ten, apart for named and unnamed, focused and passing ones.
//! Also how fast passages are made vectors on one thread. Prints JSON
//! lines: counts, scores and times, no name.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, ensure};
use serde_json::json;
use skwir_platform::embed::{StaticModel, unit};
use skwir_plugin_semantic::chunk;
use skwir_plugin_semantic::model::{Embed, Model};

use super::concepts::{CONCEPTS, Kind};
use super::{Langs, MONTHS_EN, MONTHS_FR, PARENTS, Query, Rng, Scores, made_up, styled, top_k};

/// What to measure.
pub struct Options {
    /// The bench's data folder, where the model pack is kept.
    pub root: PathBuf,
    pub seed: u64,
    /// Documents about nothing asked.
    pub noise: usize,
    /// How much of each document's text is read, in KiB (the plugin's
    /// `semantic.contents_kib`).
    pub cap_kib: usize,
    /// Where to write the set as files (a folder that does not exist or
    /// is empty), for a run of the plugin over it.
    pub write: Option<PathBuf>,
}

/// A document of the set.
struct Doc {
    path: String,
    text: String,
    concept: Option<usize>,
    /// Whether its name says its concept.
    named: bool,
    /// Whether it is about its concept, or only mentions it once.
    focused: bool,
}

/// Small talk in English: nothing a concept names.
const SMALL_TALK_EN: &[&str] = &[
    "Thank you for your message of last week.",
    "I hope you are all doing well.",
    "The weather has been rather grey these past days.",
    "We will be away from the twelfth to the twentieth.",
    "Do not hesitate to call me if anything is unclear.",
    "Everything arrived in good condition.",
    "I will get back to you as soon as possible.",
    "The children send their love.",
    "We finally found some time to rest.",
    "The garden needs a lot of attention this season.",
    "I tried to reach you yesterday afternoon without success.",
    "Let me know what suits you best.",
    "We can talk about it again next time.",
    "The office will be closed on Monday morning.",
    "As always, thank you for your patience.",
    "It took a little longer than expected.",
    "The neighbours have been very kind to us.",
    "Kind regards to everyone at home.",
    "We are looking forward to seeing you soon.",
    "Nothing has changed since my last message.",
    "Please confirm that you received this.",
    "I will be in town on Thursday if you want to stop by.",
    "The roads were quiet this morning.",
    "It is a long story, I will tell you in person.",
    "Many thanks again for your help.",
    "Most of it is done, a few details remain.",
    "I read your reply carefully.",
    "Best wishes for the coming weeks.",
    "It rained a lot over the weekend.",
    "Summer is coming quickly this year.",
];

/// Small talk in French: nothing a concept names.
const SMALL_TALK_FR: &[&str] = &[
    "Merci pour votre message de la semaine dernière.",
    "J'espère que vous allez tous bien.",
    "Le temps est plutôt gris ces derniers jours.",
    "Nous serons absents du douze au vingt.",
    "N'hésitez pas à m'appeler si quelque chose n'est pas clair.",
    "Tout est bien arrivé.",
    "Je reviens vers vous dès que possible.",
    "Les enfants vous embrassent.",
    "Nous avons enfin pu nous reposer un peu.",
    "Le jardin demande beaucoup d'attention cette saison.",
    "J'ai essayé de vous joindre hier après-midi, sans succès.",
    "Dites-moi ce qui vous arrange le mieux.",
    "Nous en reparlerons la prochaine fois.",
    "Le bureau sera fermé lundi matin.",
    "Comme toujours, merci pour votre patience.",
    "Cela a pris un peu plus de temps que prévu.",
    "Les voisins ont été très gentils avec nous.",
    "Bien des choses à tout le monde à la maison.",
    "Nous avons hâte de vous revoir.",
    "Rien n'a changé depuis mon dernier message.",
    "Merci de me confirmer la bonne réception.",
    "Je serai en ville jeudi si vous voulez passer.",
    "Les routes étaient calmes ce matin.",
    "C'est une longue histoire, je vous raconterai de vive voix.",
    "Encore merci pour votre aide.",
    "La plupart est fait, il reste quelques détails.",
    "J'ai lu votre réponse avec attention.",
    "Meilleurs vœux pour les semaines à venir.",
    "Il a beaucoup plu pendant le week-end.",
    "L'été approche à grands pas cette année.",
];

/// Sentences saying what a document is about, `{}` its subject.
const ABOUT_EN: &[&str] = &[
    "Please find attached the {}.",
    "Here is the {} we talked about.",
    "I have updated the {} this morning.",
    "Please keep the {} somewhere safe.",
    "The {} is ready, have a look when you can.",
    "Can you check the {} before Friday?",
    "I am sending you the {} again, the first one was incomplete.",
    "Below are a few remarks about the {}.",
];
const ABOUT_FR: &[&str] = &[
    "Vous trouverez ci-joint : {}.",
    "Voici, comme convenu : {}.",
    "Mis à jour ce matin : {}.",
    "À conserver précieusement : {}.",
    "C'est prêt, à regarder quand vous pouvez : {}.",
    "Pouvez-vous vérifier avant vendredi : {} ?",
    "Je vous renvoie ceci, le premier envoi était incomplet : {}.",
    "Quelques remarques au sujet de : {}.",
];

pub fn run(opts: &Options) -> Result<()> {
    let (docs, queries, relevant) = set(opts.seed, opts.noise);
    if let Some(dir) = &opts.write {
        write(dir, &docs)?;
    }
    let pack = crate::meaning::pack(&opts.root.join("models"))?;
    let model = Arc::new(Model::of_pack(&pack).context("the pack offered is no static model's")?);
    let embed = model.embedder()?;
    let cap = opts.cap_kib * 1024;

    // Each document's name, then its passages, made vectors on this
    // thread: how fast, and the vectors.
    let t = Instant::now();
    let names = docs
        .iter()
        .map(|doc| vector(&*embed, &chunk::of_path(Path::new(&doc.path))))
        .collect::<Result<Vec<_>>>()?;
    let names_s = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let mut text_bytes = 0;
    let mut passages_made = 0;
    let passages = docs
        .iter()
        .map(|doc| {
            let cut = chunk::passages(&doc.text, cap);
            passages_made += cut.len();
            text_bytes += cut.iter().map(|(_, passage)| passage.len()).sum::<usize>();
            cut.iter()
                .map(|(_, passage)| vector(&*embed, passage))
                .collect::<Result<Vec<_>>>()
        })
        .collect::<Result<Vec<_>>>()?;
    let passages_s = t.elapsed().as_secs_f64();
    // The same passages tokenized alone: what of their time is the
    // tokenizer's, the rest the rows read and summed.
    let tokenizer = StaticModel::open(
        &pack
            .static_layout()
            .context("the pack offered is no static model's")?,
    )?;
    let t = Instant::now();
    let mut tokens = 0;
    for doc in &docs {
        for (_, passage) in chunk::passages(&doc.text, cap) {
            tokens += tokenizer.token_ids(passage)?.len();
        }
    }
    let tokenize_s = t.elapsed().as_secs_f64();

    let concept_docs = docs.iter().filter(|doc| doc.concept.is_some()).count();
    println!(
        "{}",
        json!({
            "set": {
                "documents": docs.len(),
                "about_a_concept": concept_docs,
                "named": docs.iter().filter(|doc| doc.concept.is_some() && doc.named).count(),
                "focused": docs.iter().filter(|doc| doc.concept.is_some() && doc.focused).count(),
                "about_nothing_asked": docs.len() - concept_docs,
                "queries": queries.len(),
                "passages": passages_made,
                "text_kib": docs.iter().map(|doc| doc.text.len()).sum::<usize>() / 1024,
                "cap_kib": opts.cap_kib,
            },
            "one_thread": {
                "names_per_s": (docs.len() as f64 / names_s).round(),
                "passages_per_s": (passages_made as f64 / passages_s).round(),
                "text_kib_per_s": (text_bytes as f64 / 1024.0 / passages_s).round(),
                "tokenized_kib_per_s": (text_bytes as f64 / 1024.0 / tokenize_s).round(),
                "tokens_per_passage": (tokens as f64 / passages_made.max(1) as f64).round(),
            },
        })
    );

    let concept_of: Vec<Option<usize>> = docs.iter().map(|doc| doc.concept).collect();
    // Each question's scores of every document, by its name and by its
    // best passage.
    let mut by_name = Vec::with_capacity(queries.len());
    let mut by_text = Vec::with_capacity(queries.len());
    for query in &queries {
        let q = vector(&*embed, &query.text)?;
        by_name.push(names.iter().map(|name| dot(&q, name)).collect::<Vec<f32>>());
        by_text.push(
            passages
                .iter()
                .map(|passages| {
                    passages
                        .iter()
                        .map(|passage| dot(&q, passage))
                        .fold(f32::NEG_INFINITY, f32::max)
                })
                .collect::<Vec<f32>>(),
        );
    }
    for mode in ["names", "passages", "merged", "merged_by_rank"] {
        let tops: Vec<Vec<usize>> = by_name
            .iter()
            .zip(&by_text)
            .map(|(names, texts)| {
                let scores: Vec<f32> = match mode {
                    "names" => names.clone(),
                    "passages" => texts.clone(),
                    "merged" => names.iter().zip(texts).map(|(n, t)| n.max(*t)).collect(),
                    _ => by_rank(names, texts),
                };
                top_k(&scores, 10)
            })
            .collect();
        let scores = Scores::of(&tops, &concept_of, &queries, &relevant);
        println!(
            "{}",
            json!({
                "mode": mode,
                "scores": scores,
                "found_in_first_10": found(&docs, &queries, &tops),
            })
        );
    }
    Ok(())
}

/// Each document's reciprocal-rank fusion of its two scores (Cormack et
/// al., k = 60): what ranks well in either index without comparing their
/// scores, which are not of one scale (a passage's vector is the mean of
/// many more tokens than a name's).
fn by_rank(names: &[f32], texts: &[f32]) -> Vec<f32> {
    let ranks = |scores: &[f32]| {
        let mut order: Vec<usize> = (0..scores.len()).collect();
        order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
        let mut rank = vec![0usize; scores.len()];
        for (r, i) in order.into_iter().enumerate() {
            rank[i] = r;
        }
        rank
    };
    let (n, t) = (ranks(names), ranks(texts));
    n.iter()
        .zip(&t)
        .map(|(a, b)| 1.0 / (61.0 + *a as f32) + 1.0 / (61.0 + *b as f32))
        .collect()
}

/// The unit vector of `text`, as the model makes it.
fn vector(embed: &dyn Embed, text: &str) -> Result<Vec<f32>> {
    let mut v = embed
        .embed(text)?
        .with_context(|| format!("no vector made of {text:?}"))?;
    unit(&mut v);
    Ok(v)
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Of each kind of document about a concept (named or not, focused or
/// passing), how many of those its concept's questions ask are among their
/// first ten, of all those asked.
fn found(docs: &[Doc], queries: &[Query], tops: &[Vec<usize>]) -> serde_json::Value {
    // (named, focused) -> (found, asked)
    let mut counts = [[(0usize, 0usize); 2]; 2];
    for (query, top) in queries.iter().zip(tops) {
        let first: HashSet<usize> = top.iter().copied().collect();
        for (i, doc) in docs.iter().enumerate() {
            if doc.concept == Some(query.concept) {
                let count = &mut counts[usize::from(doc.named)][usize::from(doc.focused)];
                count.1 += 1;
                count.0 += usize::from(first.contains(&i));
            }
        }
    }
    let share = |(found, asked): (usize, usize)| {
        if asked == 0 {
            serde_json::Value::Null
        } else {
            json!(((found as f64 / asked as f64) * 1000.0).round() / 1000.0)
        }
    };
    json!({
        "named_focused": share(counts[1][1]),
        "named_passing": share(counts[1][0]),
        "unnamed_focused": share(counts[0][1]),
        "unnamed_passing": share(counts[0][0]),
    })
}

/// The set: its documents, its questions, and how many documents each
/// concept has (by the concept's index in `CONCEPTS`).
fn set(seed: u64, noise: usize) -> (Vec<Doc>, Vec<Query>, Vec<usize>) {
    let mut rng = Rng(seed ^ 0xD0C5);
    let mut taken = HashSet::new();
    let mut docs = Vec::new();
    let mut queries = Vec::new();
    for (i, concept) in CONCEPTS.iter().enumerate() {
        if !matches!(concept.kind, Kind::Document | Kind::Sheet | Kind::Slides) {
            continue;
        }
        // As `generate` names a concept's files.
        let langs = match i % 3 {
            0 => Langs {
                en: false,
                fr: true,
            },
            1 => Langs {
                en: true,
                fr: false,
            },
            _ => Langs { en: true, fr: true },
        };
        for k in 0..3 + rng.below(6) {
            let fr = match (langs.en, langs.fr) {
                (true, true) => rng.chance(50),
                (_, fr) => fr,
            };
            let ways = if fr { concept.fr } else { concept.en };
            let ways = &ways[..ways.len() - 1];
            let named = k % 2 == 0;
            let focused = rng.chance(50);
            let path = loop {
                let path = if named {
                    named_path(rng.pick(ways), fr, &mut rng)
                } else {
                    unnamed_path(fr, &mut rng)
                };
                if taken.insert(path.clone()) {
                    break path;
                }
            };
            let subject = (*rng.pick(ways)).to_owned();
            docs.push(Doc {
                path,
                text: text(fr, &subject, ways, focused, &mut rng),
                concept: Some(i),
                named,
                focused,
            });
        }
        for (lang, same, ways) in [("en", langs.en, concept.en), ("fr", langs.fr, concept.fr)] {
            queries.push(Query {
                text: (*ways.last().unwrap_or(&"")).to_owned(),
                concept: i,
                lang,
                same,
            });
        }
    }
    for _ in 0..noise {
        let fr = rng.chance(50);
        let path = loop {
            let path = unnamed_path(fr, &mut rng);
            if taken.insert(path.clone()) {
                break path;
            }
        };
        let subject = format!("{} {}", made_up(&mut rng), made_up(&mut rng));
        let focused = rng.chance(50);
        docs.push(Doc {
            path,
            text: text(fr, &subject, &[], focused, &mut rng),
            concept: None,
            named: false,
            focused,
        });
    }
    let relevant = (0..CONCEPTS.len())
        .map(|c| docs.iter().filter(|doc| doc.concept == Some(c)).count())
        .collect();
    (docs, queries, relevant)
}

/// A name saying `way`, as the embed bench names a concept's files.
fn named_path(way: &str, fr: bool, rng: &mut Rng) -> String {
    let mut name = styled(way, fr, rng);
    if rng.chance(50) {
        let year = 2008 + rng.below(18);
        name = format!("{name} {year}");
    }
    format!("{}/{name}.{}", rng.pick(PARENTS), rng.pick(&["txt", "md"]))
}

/// A name that says nothing of what it holds.
fn unnamed_path(fr: bool, rng: &mut Rng) -> String {
    let n = rng.below(10_000);
    let stem = match (rng.below(5), fr) {
        (0, _) => format!("scan{n:04}"),
        (1, _) => format!("doc{n}"),
        (2, false) => format!("Untitled {}", n % 40),
        (2, true) => format!("Sans titre {}", n % 40),
        (3, false) => format!("new {}", n % 40),
        (3, true) => format!("Nouveau document {}", n % 40),
        (_, false) => format!("draft {}", n % 40),
        (_, true) => format!("brouillon {}", n % 40),
    };
    format!("{}/{stem}.{}", rng.pick(PARENTS), rng.pick(&["txt", "md"]))
}

/// A document's text: a date, small talk in paragraphs, and `subject`
/// said: in a subject line and two to four sentences among the first
/// paragraphs where `focused` (`ways` of saying it varied), once in a
/// later paragraph of a longer text otherwise.
fn text(fr: bool, subject: &str, ways: &[&str], focused: bool, rng: &mut Rng) -> String {
    let (talk, about) = if fr {
        (SMALL_TALK_FR, ABOUT_FR)
    } else {
        (SMALL_TALK_EN, ABOUT_EN)
    };
    let paragraphs = if focused {
        3 + rng.below(3)
    } else {
        6 + rng.below(7)
    };
    let mut paras: Vec<Vec<String>> = (0..paragraphs)
        .map(|_| {
            (0..4 + rng.below(5))
                .map(|_| (*rng.pick(talk)).to_owned())
                .collect()
        })
        .collect();
    let say = |way: &str, rng: &mut Rng| rng.pick(about).replace("{}", way);
    if focused {
        for _ in 0..2 + rng.below(3) {
            let way = if ways.is_empty() {
                subject
            } else {
                *rng.pick(ways)
            };
            let sentence = say(way, rng);
            let para = rng.below(paragraphs.min(2));
            let at = rng.below(paras[para].len() + 1);
            paras[para].insert(at, sentence);
        }
    } else {
        let sentence = say(subject, rng);
        let para = paragraphs / 2 + rng.below(paragraphs - paragraphs / 2);
        let at = rng.below(paras[para].len() + 1);
        paras[para].insert(at, sentence);
    }
    let day = 1 + rng.below(28);
    let year = 2008 + rng.below(18);
    let mut out = if fr {
        format!("Le {day} {} {year}\n\n", rng.pick(MONTHS_FR))
    } else {
        format!("{day} {} {year}\n\n", super::cap(rng.pick(MONTHS_EN)))
    };
    if focused {
        out.push_str(if fr { "Objet : " } else { "Subject: " });
        out.push_str(subject);
        out.push_str("\n\n");
    }
    let body: Vec<String> = paras.into_iter().map(|para| para.join(" ")).collect();
    out.push_str(&body.join("\n\n"));
    out.push('\n');
    out
}

/// The set written as files under `dir`, which must not hold any.
fn write(dir: &Path, docs: &[Doc]) -> Result<()> {
    if dir.exists() {
        ensure!(
            std::fs::read_dir(dir)?.next().is_none(),
            "{} is not empty",
            dir.display()
        );
    }
    for doc in docs {
        let path = dir.join(&doc.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, &doc.text)?;
    }
    eprintln!("{} documents written", docs.len());
    Ok(())
}
