//! What the actions on add to the menus, the palette and the keys' lists:
//! made from the list whole, and put in place of what was there.

use crate::action::{Action, Applies, Count};
use skwir_core::command::{Form, Invocation};
use skwir_core::registry::{MenuItem, Submenu};
use skwir_core::words;
use skwir_core::words::{Named, Words};

/// What a file's menu asks of the selection before it shows `action`,
/// in `MenuItem::when`'s tokens: the types were checked to be words that
/// name types (`mime::names_types`), so they add no other token.
pub fn when(action: &Action) -> String {
    if action.applies == Applies::Here {
        return "empty folder".into();
    }
    let mut when = String::from("selection !place !restores");
    match action.applies {
        Applies::Files => when.push_str(" file"),
        Applies::Folders => when.push_str(" dir"),
        Applies::Both | Applies::Here => {}
    }
    match action.count {
        Count::One => when.push_str(" single"),
        Count::Several => when.push_str(" !single"),
        Count::Any => {}
    }
    if !action.types.is_empty() {
        when.push_str(" kind:");
        when.push_str(&action.types.join(","));
    }
    when
}

/// What the preview's menu asks of the file it shows before it shows
/// `action`, or `None` where it is no action for a file shown alone (a
/// folder's background, several entries).
pub fn when_shown(action: &Action) -> Option<String> {
    if action.applies == Applies::Here || action.count == Count::Several {
        return None;
    }
    let types = (!action.types.is_empty()).then(|| format!("kind:{}", action.types.join(",")));
    Some(match (action.applies, types) {
        (Applies::Folders, Some(types)) => format!("kind:folder {types}"),
        (Applies::Folders, None) => "kind:folder".into(),
        (Applies::Files, Some(types)) => format!("!kind:folder {types}"),
        (Applies::Files, None) => "!kind:folder".into(),
        (_, Some(types)) => types,
        (_, None) => String::new(),
    })
}

/// The submenu an action named: one of the menu's by its id (`@open_with`,
/// joined: the menu says it, `Submenu::joining`), else the user's, by its
/// name, two actions naming one meeting there (the user's words, one
/// owner's).
fn submenu(name: &str) -> Submenu {
    use std::hash::{Hash, Hasher};
    if let Some(id) = skwir_core::settings::submenu_of(name) {
        return Submenu::joining(id.to_owned());
    }
    // As the user wrote it (`@@Work` keeps `@Work`).
    let name = skwir_core::settings::submenu_named(name).unwrap_or(name);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    name.hash(&mut hasher);
    Submenu::new(
        format!("{}.{:016x}", crate::ID, hasher.finish()),
        Words::name_alone(name.to_owned()),
    )
}

/// The items of the actions on, in the list's order: each in the context
/// menu, and a file's in the preview's too.
pub fn items(actions: &[Action]) -> Vec<MenuItem> {
    // A submenu of the user's shows the icon its actions give it, the
    // first's (the list keeps them alike).
    let mut submenu_icons: std::collections::HashMap<&str, &skwir_core::registry::Icon> =
        std::collections::HashMap::new();
    for action in actions.iter().filter(|a| a.enabled) {
        if let (Some(name), Some(icon)) = (&action.submenu, &action.submenu_icon) {
            submenu_icons.entry(name.as_str()).or_insert(icon);
        }
    }
    let submenu_of = |name: &str| {
        let made = submenu(name);
        match submenu_icons.get(name) {
            Some(icon) if skwir_core::settings::submenu_of(name).is_none() => made.with_icon(icon),
            _ => made,
        }
    };
    let mut items = Vec::new();
    for action in actions.iter().filter(|a| a.enabled) {
        let icon = action.icon.as_ref().map(skwir_core::registry::Icon::named);
        let title = Words::name_alone(action.label.clone());
        let invocation = Invocation::new(crate::RUN).with("action", action.id.as_str());
        let mut item = MenuItem::new(
            "context",
            title.clone(),
            "",
            action.group.order(),
            invocation,
        )
        .when(&when(action));
        item.icon.clone_from(&icon);
        if let Some(name) = &action.submenu {
            item = item.submenu(submenu_of(name));
        }
        items.push(item);
        if let Some(shown) = when_shown(action) {
            let invocation = Invocation::new("ui.preview_invoke")
                .with("command", crate::RUN)
                .with("args", serde_json::json!({ "action": action.id }));
            let mut item = MenuItem::new("preview", title, "", action.group.order(), invocation);
            if !shown.is_empty() {
                item = item.when(&shown);
            }
            item.icon.clone_from(&icon);
            if let Some(name) = &action.submenu {
                item = item.submenu(submenu_of(name));
            }
            items.push(item);
        }
    }
    items
}

/// A form of `custom-actions.run` for each action on: what the palette
/// and the keyboard's lists offer, by the action's name.
pub fn forms(actions: &[Action]) -> Vec<Form> {
    actions
        .iter()
        .filter(|a| a.enabled)
        .map(|action| {
            let args = serde_json::json!({ "action": action.id });
            Form::new(args, form_title(action))
        })
        .collect()
}

/// What the palette and F1's list call `action`: its name, the submenu of
/// the user's naming it is in (one of the menu's has no words here: the
/// action alone says it, `Action::said_in`), and the file manager that
/// keeps it, if another does, so that it never reads as one of the
/// user's nor as another file manager's (ADR-152, 4); another's on the
/// folder's background says so, as one action of a file of PCManFM-Qt's
/// or Caja's is shown for what is chosen and there too. The list's check
/// refuses two of the user's that would read alike (`action::check`).
fn form_title(action: &Action) -> Words {
    let submenu = |name: &str| Named(Words::name_alone(name.to_owned()));
    let here = action.applies == Applies::Here;
    match (action.said_in(), action.from) {
        (Some(name), None) => words!(
            custom_actions_form_in = "Run { $action } from { $submenu }",
            action = action.named(),
            submenu = submenu(name),
            note = "A way to run a custom action, in the palette and F1's list of actions: action is its name, submenu the submenu it is in, both as the user wrote them."
        ),
        (None, None) => words!(
            custom_actions_form = "Run { $action }",
            action = action.named(),
            note = "A way to run a custom action, in the palette and F1's list of actions: action is its name, as the user wrote it."
        ),
        (Some(name), Some(manager)) if here => words!(
            custom_actions_form_in_kept_here =
                "Run { $action } from { $submenu } in the folder shown ({ $manager })",
            action = action.named(),
            submenu = submenu(name),
            manager = manager.name(),
            note = "A way to run, on the folder shown, an action another file manager keeps for a folder's background, in the palette and F1's list of actions: action is its name, submenu the submenu it is in, both as written there; manager is that file manager's name (Nemo), or PCManFM-Qt's and Caja's together, written “PCManFM-Qt, Caja”."
        ),
        (Some(name), Some(manager)) => words!(
            custom_actions_form_in_kept = "Run { $action } from { $submenu } ({ $manager })",
            action = action.named(),
            submenu = submenu(name),
            manager = manager.name(),
            note = "A way to run an action another file manager keeps, in the palette and F1's list of actions: action is its name, submenu the submenu it is in, both as written there; manager is that file manager's name (Dolphin, Nemo, Thunar, Nautilus), or PCManFM-Qt's and Caja's together, written “PCManFM-Qt, Caja”."
        ),
        (None, Some(manager)) if here => words!(
            custom_actions_form_kept_here = "Run { $action } in the folder shown ({ $manager })",
            action = action.named(),
            manager = manager.name(),
            note = "A way to run, on the folder shown, an action another file manager keeps for a folder's background, in the palette and F1's list of actions: action is its name, as written there; manager is that file manager's name (Nemo), or PCManFM-Qt's and Caja's together, written “PCManFM-Qt, Caja”."
        ),
        (None, Some(manager)) => words!(
            custom_actions_form_kept = "Run { $action } ({ $manager })",
            action = action.named(),
            manager = manager.name(),
            note = "A way to run an action another file manager keeps, in the palette and F1's list of actions: action is its name, as written there; manager is that file manager's name (Dolphin, Nemo, Thunar, Nautilus), or PCManFM-Qt's and Caja's together, written “PCManFM-Qt, Caja”."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{Group, Runs};
    use skwir_platform::exec::Line;

    fn action(applies: Applies, count: Count, types: &[&str]) -> Action {
        Action {
            id: "a1".into(),
            label: "Resize".into(),
            written: "convert %F".into(),
            line: Line::typed("convert %F").unwrap(),
            applies,
            count,
            types: types.iter().map(|t| (*t).to_owned()).collect(),
            runs: Runs::Background,
            keeps_terminal: false,
            group: Group::Make,
            submenu: None,
            icon: None,
            submenu_icon: None,
            enabled: true,
            from: None,
        }
    }

    #[test]
    fn what_an_action_applies_to_is_what_the_menu_asks() {
        let cases = [
            (
                Applies::Files,
                Count::Any,
                &[][..],
                "selection !place !restores file",
            ),
            (
                Applies::Folders,
                Count::One,
                &[],
                "selection !place !restores dir single",
            ),
            (
                Applies::Both,
                Count::Several,
                &["image", ".gpx"],
                "selection !place !restores !single kind:image,.gpx",
            ),
            (Applies::Here, Count::Several, &["image"], "empty folder"),
        ];
        for (applies, count, types, said) in cases {
            assert_eq!(when(&action(applies, count, types)), said);
        }
        assert_eq!(
            when_shown(&action(Applies::Files, Count::One, &["image"])).as_deref(),
            Some("!kind:folder kind:image")
        );
        assert_eq!(
            when_shown(&action(Applies::Both, Count::Any, &[])).as_deref(),
            Some("")
        );
        assert_eq!(
            when_shown(&action(Applies::Both, Count::Several, &[])),
            None
        );
        assert_eq!(when_shown(&action(Applies::Here, Count::Any, &[])), None);
    }

    #[test]
    fn the_actions_on_are_in_the_menus_in_their_order() {
        let mut off = action(Applies::Files, Count::Any, &[]);
        off.id = "b2".into();
        off.enabled = false;
        let mut grouped = action(Applies::Files, Count::Several, &[]);
        grouped.id = "c3".into();
        grouped.submenu = Some("Pictures".into());
        let items = items(&[
            action(Applies::Files, Count::Any, &[]),
            off,
            grouped.clone(),
        ]);
        let menus: Vec<&str> = items.iter().map(|i| i.menu.as_str()).collect();
        assert_eq!(
            menus,
            ["context", "preview", "context"],
            "off is shown nowhere; several are no preview's"
        );
        assert!(items.iter().all(|i| i.order == Group::Make.order()));
        assert_eq!(
            items[2].submenu.as_ref().map(|s| s.id.clone()),
            Some(submenu("Pictures").id),
            "two actions naming one submenu meet there"
        );
        assert_eq!(forms(&[grouped]).len(), 1);

        // One the menu has, joined by its id, said by the menu.
        let mut joining = action(Applies::Files, Count::Any, &[]);
        joining.submenu = Some("@open_with".into());
        let made = super::items(std::slice::from_ref(&joining));
        let joined = made[0].submenu.as_ref().unwrap();
        assert_eq!(&*joined.id, "open_with");
        assert!(joined.title.is_empty());
        assert_eq!(forms(&[joining])[0].title.english(), "Run “Resize”");
    }

    /// Another file manager's action names it in the palette, never in
    /// the menus, which say its label as written (ADR-152, 4).
    #[test]
    fn a_found_action_says_whose_it_is_in_the_palette_alone() {
        use crate::others::Manager;
        let mut found = action(Applies::Files, Count::Any, &[]);
        found.from = Some(Manager::Thunar);
        let mut grouped = found.clone();
        grouped.from = Some(Manager::Nautilus);
        grouped.submenu = Some("@@Tools".into());
        let mut joining = found.clone();
        joining.from = Some(Manager::Dolphin);
        joining.submenu = Some("@open_with".into());
        let said: Vec<String> = forms(&[
            action(Applies::Files, Count::Any, &[]),
            found.clone(),
            grouped,
            joining,
        ])
        .iter()
        .map(|f| f.title.english())
        .collect();
        assert_eq!(
            said,
            [
                "Run “Resize”",
                "Run “Resize” (Thunar)",
                "Run “Resize” from “@Tools” (Nautilus)",
                "Run “Resize” (Dolphin)",
            ]
        );
        assert!(
            items(&[found])
                .iter()
                .all(|item| item.title.english() == "Resize"),
            "the menus say it as written"
        );
    }
}
