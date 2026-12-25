# Dreamscape's story text, decided by script.
#
# The game calls the one hook, on_trigger_enter(query), after putting context in flags
# (a, b, d, notes, listened, fought, others). The script answers with ui_text(slot, text).
# A query this script has no answer for returns nothing and the game uses its built-in words.
#
#   chapter            a = act 0..3                    -> name, line
#   eye                a = act of the note 0..3, -1 for another dreamer's -> line
#   shadow:<scene id>  listened, fought, notes, others -> l1, l2, l3 (replace that scene's lines)
#   turn:<Theme>       d = depth                       -> title, line
#   turnkind:<Kind>    d = depth                       -> title, line   (a turn that is not the dream's own)
#
# After editing: oxc_scripts static story --out src/story_gen.rs --engine-path dust_engine
# (see the README).

fn chapter_card(act: Int) {
    if act == 0 {
        ui_text("name", "SURFACE")
        ui_text("line", "the worries come first. they are the easy ones to find.")
    } else if act == 1 {
        ui_text("name", "UNDERTOW")
        ui_text("line", "something is pulling, gently, from below.")
    } else if act == 2 {
        ui_text("name", "THE DEEP")
        ui_text("line", "the nightmares are not monsters. keep walking.")
    } else {
        ui_text("name", "WHAT LISTENS")
        ui_text("line", "someone has been waiting at the bottom. it is not a stranger.")
    }
}

fn eye_note(act: Int) {
    if act == 0 {
        ui_text("line", "that is your handwriting. you may not remember writing it.")
    } else if act == 1 {
        ui_text("line", "you went further than you meant to. good.")
    } else if act == 2 {
        ui_text("line", "it is easier to read down here than anywhere else.")
    } else if act == 3 {
        ui_text("line", "i wrote this one a long time ago. i have been waiting to hand it over.")
    } else {
        ui_text("line", "someone else's. you will recognise the weight of it.")
    }
}

fn shadow_scene(id: String) {
    let listened = get_flag("listened")
    let fought = get_flag("fought")
    if id == "meet" {
        ui_text("l1", "you walked a long way to sit here.")
        if listened > fought {
            ui_text("l2", "i have been walking where you walked. you stopped so often, i almost learned how.")
        } else if fought > listened {
            ui_text("l2", "i have been walking where you walked. i copied every blow. i never learned how to stop.")
        } else {
            ui_text("l2", "i have been walking where you walked. i copied every step. i never learned how to stop.")
        }
        ui_text("l3", "do you know who i am?")
    } else if id == "letting" {
        let notes = get_flag("notes")
        if notes >= 12 {
            ui_text("l1", "you read all twelve. you left the door open behind every one.")
        } else {
            ui_text("l1", "you read {notes} of them. that is enough. it was never a test.")
        }
        ui_text("l2", "there is nothing left to find down here. there is only the part where you go up.")
    }
}

fn turn_own(theme: String) {
    let depth = get_flag("d")
    if theme == "Garden" {
        ui_text("title", "THE GARDEN OPENS")
        if depth >= 6 {
            ui_text("line", "every hidden thing turns toward you, and it is a little too eager")
        } else {
            ui_text("line", "every hidden thing turns toward the light")
        }
    } else if theme == "Lobby" {
        ui_text("title", "THE ELEVATOR CHIMES")
        ui_text("line", "every floor is a different floor now")
    } else if theme == "CursedForest" {
        ui_text("title", "THE TREES TURN THEIR HEADS")
        if depth >= 4 {
            ui_text("line", "something old is walking, and it knows your name")
        } else {
            ui_text("line", "something old is walking")
        }
    } else if theme == "Clocktower" {
        ui_text("title", "THE BELL STRIKES THIRTEEN")
        ui_text("line", "time stops to hear it")
    }
}

fn turn_generic(kind: String) {
    let depth = get_flag("d")
    if kind == "Blackout" {
        ui_text("title", "THE LIGHTS GO OUT")
        if depth >= 6 {
            ui_text("line", "keep moving; it passes, but it is not always empty")
        } else {
            ui_text("line", "keep moving; it will pass")
        }
    } else if kind == "Hunt" {
        ui_text("title", "SOMETHING NOTICED YOU")
        ui_text("line", "it is coming")
    } else if kind == "Hush" {
        ui_text("title", "THE DREAM HOLDS ITS BREATH")
        ui_text("line", "everything stops... for now")
    }
}

fn on_trigger_enter(other: String) {
    if other == "chapter" {
        chapter_card(get_flag("a"))
    } else if other == "eye" {
        eye_note(get_flag("a"))
    } else if starts_with(other, "shadow:") {
        shadow_scene(replace(other, "shadow:", ""))
    } else if starts_with(other, "turn:") {
        turn_own(replace(other, "turn:", ""))
    } else if starts_with(other, "turnkind:") {
        turn_generic(replace(other, "turnkind:", ""))
    }
}
