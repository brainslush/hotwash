//! ACE's words in plain English. One that is not known is shown as it is.

/// A part of the body.
pub(crate) fn part(ace: &str) -> &str {
    match ace {
        "leftarm" => "left arm",
        "rightarm" => "right arm",
        "leftleg" => "left leg",
        "rightleg" => "right leg",
        other => other,
    }
}

/// Parts of the body by their bits: "left arm and left leg".
pub(crate) fn parts(bits: u32) -> String {
    const PARTS: [&str; 6] = [
        "head",
        "body",
        "left arm",
        "right arm",
        "left leg",
        "right leg",
    ];
    let there = PARTS.iter().enumerate();
    let there = there.filter(|(at, _)| bits & (1 << at) != 0);
    let there: Vec<&str> = there.map(|(_, part)| *part).collect();
    match &there[..] {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// How strongly somebody bleeds, none if he does not. ACE has limits at 0.1, 0.5 and 1 of the loss
/// that knocks a man out, which is half of what his heart pumps; its rate is a part of the latter.
pub(crate) fn bleeding(rate: f32) -> Option<&'static str> {
    match rate {
        rate if rate <= 0.0 => None,
        rate if rate < 0.05 => Some("slowly"),
        rate if rate < 0.25 => Some("moderately"),
        rate if rate < 0.5 => Some("heavily"),
        _ => Some("massively"),
    }
}

/// How bad a wound is, and of which kind.
pub(crate) fn wound(severity: &str, kind: &str) -> String {
    let severity = if severity == "minor" {
        "small"
    } else {
        severity
    };
    let kind = match kind {
        "Abrasion" => "graze",
        "Avulsion" => "avulsion",
        "Contusion" => "bruise",
        "Crush" => "crush wound",
        "Cut" => "cut",
        "Laceration" => "tear",
        "PunctureWound" => "puncture wound",
        "ThermalBurn" => "burn",
        "VelocityWound" => "velocity wound",
        other => other,
    };
    format!("{severity} {kind}")
}

/// Which of two severities is worse is what the higher number says.
pub(crate) fn rank(severity: &str) -> u8 {
    match severity {
        "large" => 3,
        "medium" => 2,
        "minor" => 1,
        _ => 0,
    }
}

/// What was done to a patient. Of medicine and infusions the item says it.
pub(crate) fn treatment(what: &str, item: Option<&str>) -> String {
    match (what, item) {
        ("medicine" | "iv", Some(item)) => self::item(item),
        ("iv", None) => "IV".to_owned(),
        ("tourniquet_off", _) => "tourniquet off".to_owned(),
        ("cpr", _) => "CPR".to_owned(),
        ("full_heal", _) => "full heal".to_owned(),
        (other, _) => other.to_owned(),
    }
}

fn item(class: &str) -> String {
    let known = match class {
        "ACE_morphine" => Some("morphine"),
        "ACE_epinephrine" => Some("epinephrine"),
        "ACE_adenosine" => Some("adenosine"),
        "ACE_painkillers" => Some("painkillers"),
        _ => None,
    };
    let fluid = || {
        let (fluid, rest) = class.strip_prefix("ACE_")?.split_once("IV")?;
        let ml = match rest {
            "" => "1000",
            "_500" => "500",
            "_250" => "250",
            _ => return None,
        };
        matches!(fluid, "saline" | "plasma" | "blood").then(|| format!("{fluid} {ml} ml"))
    };
    let known = known.map(str::to_owned).or_else(fluid);
    known.unwrap_or_else(|| class.to_owned())
}

/// What ACE gives as the cause of a death: the state he was in and what ended it. None where it does
/// not know: it says `#scripted` of every death that is not its own, also when a player leaves or
/// respawns.
pub(crate) fn cause(ace: &str) -> Option<&str> {
    Some(match ace {
        "FatalInjury:Death" => "fatal wound",
        "CardiacArrest:Timeout" => "cardiac arrest, not revived",
        "CardiacArrest:Bleedout" => "bled out",
        "CardiacArrest:Execution" => "wounded again in cardiac arrest",
        "Unconscious:DeathAI" | "CardiacArrest:DeathAI" => {
            "unconscious (this mission lets AI die of it)"
        }
        "#scripted" | "#setDead" => return None,
        other => other,
    })
}

/// What wounded a man if it was no weapon. ACE puts it in the place of the ammunition.
pub(crate) fn accident(ammo: &str) -> Option<&'static str> {
    Some(match ammo {
        "falling" => "fall",
        "vehiclecrash" => "vehicle crash",
        "vehiclehit" => "vehicle hit",
        "collision" => "collision",
        "drowning" => "drowning",
        "fire" => "fire",
        _ => return None,
    })
}

/// The calibre in the class name of ammunition, such as `B_556x45_Ball`. None if there is none that
/// is known: a number alone does not say where its point is.
pub(crate) fn calibre(ammo: &str) -> Option<&'static str> {
    ammo.split('_').find_map(|word| {
        let (wide, long) = word.split_once('x')?;
        long.starts_with(|c: char| c.is_ascii_digit())
            .then_some(())?;
        Some(match wide {
            "545" => "5.45 mm",
            "556" => "5.56 mm",
            "57" | "570" => "5.7 mm",
            "58" | "580" => "5.8 mm",
            "65" => "6.5 mm",
            "68" => "6.8 mm",
            "762" => "7.62 mm",
            "792" => "7.92 mm",
            "9" => "9 mm",
            "93" => "9.3 mm",
            "127" => "12.7 mm",
            "145" => "14.5 mm",
            _ => return None,
        })
    })
}
