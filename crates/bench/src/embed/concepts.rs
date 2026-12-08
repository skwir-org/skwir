//! What the names of `skwir-bench embed`'s set mean: concepts said in
//! English and in French, several ways each. Files are named with the
//! first ways of their concept's languages; a search asks with the last
//! way of each language, which no file is named with: a paraphrase, or a
//! translation where the concept's files are all in the other language.
//! Made up for the bench: no real file, person or company is named.

/// What a concept's files are, which says their extensions and whether a
/// folder names them (pictures of a day, whose own names say nothing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Document,
    Sheet,
    Slides,
    Picture,
    /// A folder of pictures, named by the concept, its files `IMG_0042.jpg`.
    Album,
    Sound,
    Video,
    Code,
}

pub struct Concept {
    pub kind: Kind,
    /// English ways of saying it, the last kept for queries.
    pub en: &'static [&'static str],
    /// French ways, the last kept for queries.
    pub fr: &'static [&'static str],
}

const fn c(kind: Kind, en: &'static [&'static str], fr: &'static [&'static str]) -> Concept {
    Concept { kind, en, fr }
}

use Kind::{Album, Code, Document, Picture, Sheet, Slides, Sound, Video};

pub const CONCEPTS: &[Concept] = &[
    c(
        Document,
        &[
            "electricity bill",
            "power bill",
            "electric invoice",
            "energy bill",
        ],
        &[
            "facture électricité",
            "facture d'électricité",
            "facture énergie",
            "note d'électricité",
        ],
    ),
    c(
        Document,
        &[
            "water bill",
            "water invoice",
            "water utility bill",
            "water charges",
        ],
        &[
            "facture eau",
            "facture d'eau",
            "relevé eau",
            "consommation d'eau",
        ],
    ),
    c(
        Document,
        &[
            "internet bill",
            "phone bill",
            "broadband invoice",
            "mobile plan invoice",
        ],
        &[
            "facture internet",
            "facture téléphone",
            "abonnement box",
            "forfait mobile",
        ],
    ),
    c(
        Document,
        &["tax return", "income tax", "tax declaration", "tax filing"],
        &[
            "déclaration de revenus",
            "impôts sur le revenu",
            "déclaration d'impôts",
            "avis d'imposition",
        ],
    ),
    c(
        Document,
        &[
            "payslip",
            "salary slip",
            "pay stub",
            "monthly pay statement",
        ],
        &[
            "fiche de paie",
            "bulletin de salaire",
            "bulletin de paie",
            "fiche de salaire",
        ],
    ),
    c(
        Document,
        &[
            "bank statement",
            "account statement",
            "monthly statement",
            "checking account summary",
        ],
        &[
            "relevé bancaire",
            "relevé de compte",
            "extrait de compte",
            "relevé mensuel de la banque",
        ],
    ),
    c(
        Document,
        &[
            "lease agreement",
            "rental contract",
            "tenancy agreement",
            "apartment lease",
        ],
        &[
            "bail de location",
            "contrat de location",
            "bail appartement",
            "contrat de bail",
        ],
    ),
    c(
        Document,
        &[
            "home insurance",
            "house insurance policy",
            "homeowner insurance",
            "property insurance",
        ],
        &[
            "assurance habitation",
            "contrat assurance maison",
            "attestation assurance habitation",
            "assurance logement",
        ],
    ),
    c(
        Document,
        &[
            "car insurance",
            "auto insurance",
            "vehicle insurance policy",
            "motor insurance",
        ],
        &[
            "assurance auto",
            "assurance voiture",
            "attestation assurance véhicule",
            "contrat assurance automobile",
        ],
    ),
    c(
        Picture,
        &[
            "receipt",
            "purchase receipt",
            "till receipt",
            "proof of purchase",
        ],
        &[
            "ticket de caisse",
            "reçu",
            "ticket d'achat",
            "preuve d'achat",
        ],
    ),
    c(
        Document,
        &["mortgage", "home loan", "loan agreement", "mortgage offer"],
        &[
            "prêt immobilier",
            "crédit immobilier",
            "offre de prêt",
            "emprunt pour la maison",
        ],
    ),
    c(
        Document,
        &[
            "pension statement",
            "retirement plan",
            "retirement savings",
            "pension fund",
        ],
        &[
            "relevé retraite",
            "plan d'épargne retraite",
            "épargne retraite",
            "caisse de retraite",
        ],
    ),
    c(
        Document,
        &[
            "prescription",
            "doctor's prescription",
            "medication prescription",
            "medical prescription",
        ],
        &[
            "ordonnance",
            "ordonnance médicale",
            "ordonnance médicaments",
            "prescription du médecin",
        ],
    ),
    c(
        Document,
        &[
            "blood test results",
            "lab results",
            "blood work",
            "laboratory report",
        ],
        &[
            "analyses de sang",
            "résultats d'analyses",
            "bilan sanguin",
            "compte rendu de laboratoire",
        ],
    ),
    c(
        Document,
        &[
            "health insurance claim",
            "medical reimbursement",
            "insurance refund statement",
            "health claim",
        ],
        &[
            "remboursement mutuelle",
            "décompte sécurité sociale",
            "remboursement soins",
            "relevé de la mutuelle",
        ],
    ),
    c(
        Document,
        &[
            "vaccination record",
            "immunization card",
            "vaccine certificate",
            "shot record",
        ],
        &[
            "carnet de vaccination",
            "certificat de vaccination",
            "attestation vaccinale",
            "vaccins à jour",
        ],
    ),
    c(
        Picture,
        &[
            "passport scan",
            "identity card",
            "ID card copy",
            "passport copy",
        ],
        &[
            "copie passeport",
            "carte d'identité",
            "scan pièce d'identité",
            "copie carte d'identité",
        ],
    ),
    c(
        Picture,
        &[
            "driving licence",
            "driver's license",
            "driver license scan",
            "driving permit",
        ],
        &[
            "permis de conduire",
            "copie permis",
            "scan permis de conduire",
            "permis voiture",
        ],
    ),
    c(
        Document,
        &[
            "birth certificate",
            "certificate of birth",
            "birth record",
            "birth registration",
        ],
        &[
            "acte de naissance",
            "extrait d'acte de naissance",
            "certificat de naissance",
            "copie acte naissance",
        ],
    ),
    c(
        Document,
        &["resume", "curriculum vitae", "CV", "job resume"],
        &[
            "curriculum vitae",
            "CV",
            "candidature CV",
            "parcours professionnel",
        ],
    ),
    c(
        Document,
        &[
            "cover letter",
            "application letter",
            "motivation letter",
            "job application letter",
        ],
        &[
            "lettre de motivation",
            "lettre de candidature",
            "courrier de candidature",
            "motivation candidature",
        ],
    ),
    c(
        Document,
        &[
            "employment contract",
            "job offer",
            "work contract",
            "offer letter",
        ],
        &[
            "contrat de travail",
            "promesse d'embauche",
            "contrat CDI",
            "offre d'emploi",
        ],
    ),
    c(
        Document,
        &[
            "meeting minutes",
            "meeting notes",
            "minutes of the meeting",
            "team meeting notes",
        ],
        &[
            "compte rendu de réunion",
            "notes de réunion",
            "procès-verbal",
            "CR réunion",
        ],
    ),
    c(
        Slides,
        &[
            "quarterly report",
            "quarterly results",
            "Q3 report",
            "quarterly business review",
        ],
        &[
            "rapport trimestriel",
            "résultats trimestriels",
            "bilan trimestriel",
            "point trimestriel",
        ],
    ),
    c(
        Sheet,
        &[
            "household budget",
            "monthly budget",
            "expense tracker",
            "budget",
        ],
        &[
            "budget familial",
            "budget mensuel",
            "suivi des dépenses",
            "tableau des dépenses",
        ],
    ),
    c(
        Slides,
        &["presentation", "slides", "slide deck", "pitch deck"],
        &[
            "présentation",
            "diaporama",
            "support de présentation",
            "transparents",
        ],
    ),
    c(
        Document,
        &[
            "project plan",
            "project roadmap",
            "project schedule",
            "work plan",
        ],
        &[
            "plan de projet",
            "feuille de route",
            "planning projet",
            "calendrier du projet",
        ],
    ),
    c(
        Document,
        &[
            "client invoice",
            "sales invoice",
            "billing statement",
            "invoice to customer",
        ],
        &[
            "facture client",
            "facture de vente",
            "note d'honoraires",
            "facturation client",
        ],
    ),
    c(
        Document,
        &["quote", "estimate", "price quotation", "cost estimate"],
        &["devis", "estimation", "proposition de prix", "chiffrage"],
    ),
    c(
        Document,
        &[
            "user manual",
            "instruction manual",
            "owner's guide",
            "user guide",
        ],
        &[
            "mode d'emploi",
            "notice d'utilisation",
            "manuel utilisateur",
            "guide d'utilisation",
        ],
    ),
    c(
        Document,
        &[
            "warranty",
            "guarantee certificate",
            "warranty card",
            "product warranty",
        ],
        &[
            "garantie",
            "certificat de garantie",
            "bon de garantie",
            "garantie produit",
        ],
    ),
    c(
        Document,
        &[
            "recipe",
            "cooking recipe",
            "chocolate cake recipe",
            "dinner recipes",
        ],
        &[
            "recette",
            "recette de cuisine",
            "recette gâteau au chocolat",
            "recettes du dîner",
        ],
    ),
    c(
        Document,
        &[
            "shopping list",
            "grocery list",
            "things to buy",
            "supermarket list",
        ],
        &[
            "liste de courses",
            "liste des courses",
            "courses à faire",
            "liste supermarché",
        ],
    ),
    c(
        Document,
        &["to do list", "task list", "checklist", "things to do"],
        &[
            "liste de tâches",
            "choses à faire",
            "pense-bête",
            "tâches à faire",
        ],
    ),
    c(
        Album,
        &[
            "wedding photos",
            "wedding pictures",
            "marriage ceremony",
            "wedding album",
        ],
        &[
            "photos de mariage",
            "mariage",
            "cérémonie de mariage",
            "album du mariage",
        ],
    ),
    c(
        Album,
        &[
            "beach holiday",
            "summer vacation by the sea",
            "seaside trip",
            "beach vacation",
        ],
        &[
            "vacances à la plage",
            "vacances d'été à la mer",
            "séjour au bord de la mer",
            "congés à la plage",
        ],
    ),
    c(
        Album,
        &[
            "ski trip",
            "winter sports holiday",
            "skiing week",
            "mountain ski vacation",
        ],
        &[
            "vacances au ski",
            "sports d'hiver",
            "semaine de ski",
            "séjour à la montagne",
        ],
    ),
    c(
        Album,
        &[
            "birthday party",
            "birthday celebration",
            "kid's birthday",
            "birthday photos",
        ],
        &[
            "anniversaire",
            "fête d'anniversaire",
            "goûter d'anniversaire",
            "photos d'anniversaire",
        ],
    ),
    c(
        Album,
        &[
            "christmas",
            "christmas holidays",
            "christmas dinner",
            "christmas eve",
        ],
        &[
            "noël",
            "vacances de noël",
            "repas de noël",
            "réveillon de noël",
        ],
    ),
    c(
        Album,
        &[
            "baby photos",
            "newborn pictures",
            "baby's first months",
            "infant photos",
        ],
        &[
            "photos bébé",
            "naissance",
            "nouveau-né",
            "premiers mois de bébé",
        ],
    ),
    c(
        Album,
        &["garden", "vegetable garden", "gardening", "backyard plants"],
        &["jardin", "potager", "jardinage", "plantes du jardin"],
    ),
    c(
        Document,
        &[
            "home renovation",
            "kitchen remodel",
            "renovation works",
            "house repairs",
        ],
        &[
            "travaux maison",
            "rénovation cuisine",
            "travaux de rénovation",
            "réparations dans la maison",
        ],
    ),
    c(
        Picture,
        &[
            "floor plan",
            "house blueprint",
            "apartment layout",
            "architectural drawing",
        ],
        &[
            "plan de la maison",
            "plan d'appartement",
            "plan de l'architecte",
            "plans du logement",
        ],
    ),
    c(
        Sheet,
        &[
            "moving house",
            "relocation checklist",
            "moving boxes inventory",
            "move to a new apartment",
        ],
        &[
            "déménagement",
            "liste déménagement",
            "inventaire des cartons",
            "emménagement",
        ],
    ),
    c(
        Document,
        &[
            "car service",
            "car maintenance",
            "vehicle repair invoice",
            "oil change",
        ],
        &[
            "entretien voiture",
            "révision auto",
            "réparation véhicule",
            "vidange",
        ],
    ),
    c(
        Document,
        &[
            "train ticket",
            "rail ticket",
            "train booking",
            "railway journey confirmation",
        ],
        &[
            "billet de train",
            "réservation train",
            "titre de transport train",
            "voyage en train",
        ],
    ),
    c(
        Document,
        &[
            "flight booking",
            "plane ticket",
            "boarding pass",
            "airline reservation",
        ],
        &[
            "billet d'avion",
            "réservation vol",
            "carte d'embarquement",
            "confirmation de vol",
        ],
    ),
    c(
        Document,
        &[
            "hotel booking",
            "hotel reservation",
            "accommodation booking",
            "room confirmation",
        ],
        &[
            "réservation hôtel",
            "réservation d'hébergement",
            "confirmation de chambre",
            "nuit à l'hôtel",
        ],
    ),
    c(
        Document,
        &[
            "travel itinerary",
            "trip itinerary",
            "travel plan",
            "road trip route",
        ],
        &[
            "itinéraire de voyage",
            "programme du voyage",
            "plan de voyage",
            "trajet du road trip",
        ],
    ),
    c(
        Picture,
        &["city map", "hiking map", "trail map", "street map"],
        &[
            "plan de la ville",
            "carte de randonnée",
            "carte des sentiers",
            "plan des rues",
        ],
    ),
    c(
        Document,
        &[
            "homework",
            "school assignment",
            "math homework",
            "exercises for school",
        ],
        &[
            "devoirs",
            "devoir maison",
            "exercices de maths",
            "travail scolaire",
        ],
    ),
    c(
        Document,
        &["report card", "school report", "term report", "grades"],
        &[
            "bulletin scolaire",
            "bulletin de notes",
            "relevé de notes",
            "carnet de notes",
        ],
    ),
    c(
        Document,
        &["thesis", "dissertation", "master's thesis", "PhD thesis"],
        &["mémoire", "thèse", "mémoire de master", "thèse de doctorat"],
    ),
    c(
        Document,
        &[
            "lecture notes",
            "course notes",
            "class notes",
            "study notes",
        ],
        &[
            "notes de cours",
            "cours magistral",
            "polycopié",
            "fiches de révision",
        ],
    ),
    c(
        Document,
        &["exam", "final exam", "test paper", "exam questions"],
        &["examen", "partiel", "sujet d'examen", "épreuve"],
    ),
    c(
        Document,
        &[
            "research paper",
            "scientific article",
            "journal article",
            "conference paper",
        ],
        &[
            "article scientifique",
            "publication de recherche",
            "article de revue",
            "communication de conférence",
        ],
    ),
    c(
        Document,
        &["sheet music", "music score", "piano score", "guitar tabs"],
        &[
            "partition",
            "partition de piano",
            "partition musicale",
            "tablature guitare",
        ],
    ),
    c(
        Sound,
        &[
            "podcast episode",
            "podcast",
            "interview recording",
            "radio show",
        ],
        &[
            "épisode de podcast",
            "balado",
            "enregistrement d'entretien",
            "émission de radio",
        ],
    ),
    c(
        Sound,
        &["voice memo", "voice recording", "audio note", "dictation"],
        &["mémo vocal", "enregistrement vocal", "note audio", "dictée"],
    ),
    c(
        Video,
        &[
            "home video",
            "family video",
            "video clip",
            "camcorder footage",
        ],
        &[
            "vidéo de famille",
            "film de famille",
            "vidéo souvenir",
            "séquence caméscope",
        ],
    ),
    c(
        Code,
        &["backup", "system backup", "archive copy", "data backup"],
        &[
            "sauvegarde",
            "sauvegarde système",
            "copie de sauvegarde",
            "archive des données",
        ],
    ),
    c(
        Picture,
        &[
            "wallpaper",
            "desktop background",
            "screen background",
            "lock screen image",
        ],
        &[
            "fond d'écran",
            "image de fond",
            "arrière-plan du bureau",
            "fond d'écran de verrouillage",
        ],
    ),
    c(
        Picture,
        &["logo", "company logo", "brand logo", "logo design"],
        &[
            "logo",
            "logo entreprise",
            "identité visuelle",
            "création de logo",
        ],
    ),
    c(
        Document,
        &[
            "letter template",
            "form template",
            "document template",
            "template",
        ],
        &[
            "modèle de lettre",
            "modèle",
            "gabarit",
            "modèle de document",
        ],
    ),
    c(
        Document,
        &[
            "non-disclosure agreement",
            "confidentiality agreement",
            "NDA",
            "service agreement",
        ],
        &[
            "accord de confidentialité",
            "clause de confidentialité",
            "contrat de prestation",
            "convention de services",
        ],
    ),
    c(
        Document,
        &[
            "vet visit",
            "veterinary record",
            "dog vaccination",
            "cat health record",
        ],
        &[
            "vétérinaire",
            "carnet de santé du chien",
            "visite chez le véto",
            "vaccins du chat",
        ],
    ),
    c(
        Sheet,
        &[
            "running log",
            "workout plan",
            "training schedule",
            "marathon training",
        ],
        &[
            "programme d'entraînement",
            "course à pied",
            "plan d'entraînement marathon",
            "séances de sport",
        ],
    ),
    c(
        Document,
        &["meal plan", "diet plan", "weekly menu", "nutrition plan"],
        &[
            "menu de la semaine",
            "plan alimentaire",
            "régime",
            "menus hebdomadaires",
        ],
    ),
    c(
        Picture,
        &[
            "vehicle registration",
            "car title",
            "car registration document",
            "bill of sale for a car",
        ],
        &[
            "carte grise",
            "certificat d'immatriculation",
            "acte de vente du véhicule",
            "achat de la voiture",
        ],
    ),
    c(
        Picture,
        &[
            "family tree",
            "genealogy",
            "ancestry chart",
            "family history",
        ],
        &[
            "arbre généalogique",
            "généalogie",
            "ascendance",
            "histoire de la famille",
        ],
    ),
    c(
        Sheet,
        &[
            "wedding planning",
            "guest list",
            "seating plan",
            "wedding budget",
        ],
        &[
            "organisation du mariage",
            "liste des invités",
            "plan de table",
            "budget du mariage",
        ],
    ),
    c(
        Document,
        &[
            "donation receipt",
            "charity donation",
            "tax deductible donation",
            "gift to a charity",
        ],
        &[
            "reçu fiscal de don",
            "don à une association",
            "reçu de don",
            "dons caritatifs",
        ],
    ),
    c(
        Sheet,
        &[
            "job search",
            "job applications",
            "job hunting",
            "applications sent",
        ],
        &[
            "recherche d'emploi",
            "candidatures envoyées",
            "suivi des candidatures",
            "recherche de travail",
        ],
    ),
    c(
        Document,
        &[
            "resignation letter",
            "notice of resignation",
            "letter of resignation",
            "quitting job letter",
        ],
        &[
            "lettre de démission",
            "démission",
            "préavis de démission",
            "courrier de démission",
        ],
    ),
    c(
        Document,
        &[
            "school enrollment",
            "registration form",
            "enrollment form",
            "admission form",
        ],
        &[
            "inscription scolaire",
            "formulaire d'inscription",
            "dossier d'inscription",
            "fiche d'inscription",
        ],
    ),
    c(
        Sheet,
        &["contact list", "address book", "phone numbers", "contacts"],
        &[
            "carnet d'adresses",
            "liste de contacts",
            "numéros de téléphone",
            "répertoire",
        ],
    ),
    c(
        Sheet,
        &["weekly schedule", "timetable", "calendar", "agenda"],
        &[
            "emploi du temps",
            "planning hebdomadaire",
            "calendrier",
            "agenda",
        ],
    ),
    c(
        Document,
        &[
            "plumber invoice",
            "plumbing repair",
            "boiler repair",
            "heating maintenance",
        ],
        &[
            "facture plombier",
            "réparation plomberie",
            "dépannage chaudière",
            "entretien du chauffage",
        ],
    ),
    c(
        Album,
        &["concert", "live music", "gig", "concert night"],
        &["concert", "musique live", "spectacle", "soirée concert"],
    ),
    c(
        Album,
        &[
            "museum visit",
            "art exhibition",
            "gallery tour",
            "exhibition",
        ],
        &["visite du musée", "exposition d'art", "galerie", "expo"],
    ),
    c(
        Album,
        &["hiking", "mountain hike", "trekking", "trail walk"],
        &["randonnée", "rando en montagne", "trek", "balade en forêt"],
    ),
    c(
        Album,
        &[
            "camping",
            "campsite",
            "tent camping trip",
            "camping holiday",
        ],
        &[
            "camping",
            "terrain de camping",
            "vacances sous la tente",
            "séjour en camping",
        ],
    ),
    c(
        Album,
        &[
            "graduation",
            "graduation ceremony",
            "commencement",
            "diploma day",
        ],
        &[
            "remise des diplômes",
            "cérémonie de diplôme",
            "fin d'études",
            "diplômé",
        ],
    ),
    c(
        Code,
        &[
            "source code",
            "program source",
            "software project",
            "code repository",
        ],
        &[
            "code source",
            "projet logiciel",
            "sources du programme",
            "dépôt de code",
        ],
    ),
    c(
        Code,
        &[
            "database dump",
            "sql export",
            "database backup",
            "data export",
        ],
        &[
            "export base de données",
            "sauvegarde base",
            "dump SQL",
            "export des données",
        ],
    ),
    c(
        Picture,
        &["screenshot", "screen capture", "screengrab", "print screen"],
        &[
            "capture d'écran",
            "copie d'écran",
            "capture",
            "impression écran",
        ],
    ),
    c(
        Document,
        &[
            "letter to landlord",
            "complaint letter",
            "registered letter",
            "formal letter",
        ],
        &[
            "lettre au propriétaire",
            "lettre de réclamation",
            "courrier recommandé",
            "lettre officielle",
        ],
    ),
    c(
        Document,
        &[
            "parking ticket",
            "traffic fine",
            "speeding ticket",
            "penalty notice",
        ],
        &[
            "amende",
            "contravention",
            "PV de stationnement",
            "avis de contravention",
        ],
    ),
    c(
        Album,
        &[
            "kids drawings",
            "children's artwork",
            "child drawing",
            "crayon drawings",
        ],
        &[
            "dessins des enfants",
            "dessin d'enfant",
            "coloriages",
            "œuvres des enfants",
        ],
    ),
];
