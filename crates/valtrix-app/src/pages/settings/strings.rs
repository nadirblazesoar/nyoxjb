// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Strings of the settings pages and of the dense overlays (ru / en here, other
//! languages in `strings/`). Format strings use `{}` placeholders.

use valtrix_core::config::Language;

macro_rules! strings {
    ($($name:ident: $ru:expr, $en:expr;)*) => {
        pub struct Ss {
            $(pub $name: &'static str,)*
        }
        pub static RU: Ss = Ss { $($name: $ru,)* };
        pub static EN: Ss = Ss { $($name: $en,)* };
    };
}

// Other languages: `strings/<code>.rs`, `Ss { …, ..EN }` (a missing field falls back to English).
mod de;
mod es;
mod fr;
mod pl;
mod pt_br;
mod uk;

pub fn ss(lang: Language) -> &'static Ss {
    match lang {
        Language::Ru => &RU,
        Language::En => &EN,
        Language::Uk => &uk::SS,
        Language::De => &de::SS,
        Language::Fr => &fr::SS,
        Language::Es => &es::SS,
        Language::PtBr => &pt_br::SS,
        Language::Pl => &pl::SS,
    }
}

// The `p_…` lines are the game's own property names: Ukrainian and Polish have no game
// translation and keep the English ones, like every other game text.
strings! {
    tab_general: "Общие", "General";
    tab_hotkeys: "Хоткеи", "Hotkeys";
    tab_data: "Данные и сеть", "Data & network";
    hk_game: "В игре", "Over the game";
    hk_app: "В окне Valtrix", "Inside the Valtrix window";
    hk_expedition: "Цены наград Экспедиции", "Expedition reward prices";
    hk_craft: "Ассистент крафта", "Crafting assistant";
    hk_undo: "Крафт: отменить", "Crafting: undo";
    hk_redo: "Крафт: повторить", "Crafting: redo";
    hk_hint: "Esc отменяет запись. Выключенный хоткей не отбирается у игры.", "Esc cancels the recording. A hotkey that is switched off is not taken from the game.";
    hk_conflict_fmt: "{} уже занят: {}", "{} is already used: {}";
    look_title: "Вид оверлея", "Overlay look";
    style_minimal: "Минималистичный", "Minimal";
    style_game: "Игровой", "Game";
    tip_detailed: "Всё о предмете, карточка оценки, фильтры, лоты и объяснение цены.", "Everything about the item, the estimate card, filters, listings and why the price is what it is.";
    tip_compact: "Одна строка цены и лоты, моды свёрнуты.", "One price line and the listings; the modifiers are closed.";
    tip_minimal: "Как Exiled Exchange 2: моды сразу открыты для правки, ниже плотный список цен.", "Like Exiled Exchange 2: the modifiers are open for quick edits, then a dense list of prices.";
    tip_game: "Предмет как в игре: клик по моду включает его в поиск. Только лоты, без оценки.", "The item as in the game: click a modifier to search by it. Listings only, no estimate.";
    estimate_off: "В игровом виде не показывается.", "Not shown in the Game look.";
    preview_show: "Показать пример", "Show an example";
    preview_hide: "Скрыть пример", "Hide the example";
    preview_hint: "Демо-предмет, без запросов к сайту торговли. Сразу повторяет настройки.", "A demo item, without trade requests. It follows the settings at once.";
    pos_title: "Позиция и размер", "Position and size";
    peek: "Закрывать, когда отпущен модификатор", "Close when the modifier is let go";
    peek_hint: "Держишь Alt (или Ctrl, Shift) из сочетания после нажатия: оверлей виден, пока клавиша зажата, и закрывается, когда отпущена. Курсор на оверлее оставляет его открытым. Короткое нажатие работает как раньше.", "Keep the hotkey's Alt (or Ctrl, Shift) held after the press: the overlay shows while it is held and closes when it is let go. The cursor on the overlay keeps it open. A short press works as before.";
    pos_save: "Запомнить текущее место", "Remember the current place";
    pos_save_hint: "Покажи пример, перетащи его за заголовок на нужное место и нажми кнопку.", "Show the example, drag it by its title where you want it, then press the button.";
    pos_saved: "Место сохранено", "Place remembered";
    advanced: "Дополнительно", "Advanced";
    reset: "Сбросить настройки прайс-чекера", "Reset Price Checker settings";
    reset_hint: "Хоткей и лига останутся как есть.", "The hotkey and the league stay as they are.";
    more_filters: "Ещё фильтры", "More filters";
    open_settings: "Настройки прайс-чекера", "Price Checker settings";
    cur_as_listed: "Как в лотах", "As listed";
    click_filter: "Клик: искать по этой строке или нет", "Click: search by this line or not";
    pc_off_hint: "Прайс-чекер выключен: клавиша остаётся у игры, предметы не проверяются.", "The Price Checker is off: the key stays with the game and no item is checked.";
    ticks_title: "Галочки при проверке", "Filters on at a check";
    ticks_key: "Ключевые моды", "Key modifiers";
    ticks_totals: "Суммарные значения", "Totals";
    ticks_all: "Все моды", "Every modifier";
    ticks_key_hint: "Магический или редкий предмет ищется по своим ценным модам: меньше лотов, зато похожих.",
        "A magic or rare item is searched by its valuable modifiers: fewer listings, but like it.";
    ticks_totals_hint: "Как в Exiled Exchange 2. Отдельные моды не отмечены. Поиск идёт по суммарному здоровью и сопротивлениям, скорости передвижения и урону или защите предмета: лотов больше, они дешевле. Редкий ценный мод отмечайте сами.",
        "As in Exiled Exchange 2. No single modifier is on. The search goes by total life and resistances, movement speed and the item's damage or defence: more listings, and cheaper. Tick a rare valuable modifier yourself.";
    ticks_all_hint: "Отмечены все моды предмета, кроме рун. Самый узкий поиск: лотов может не найтись.",
        "Every modifier of the item is on, except runes. The narrowest search: there may be no listings.";
    autostart_hint: "Добавляет Valtrix в автозагрузку твоего пользователя Windows. Если перенёс программу, запусти её один раз из новой папки.", "Adds Valtrix to the apps Windows starts for your user. Moved the program? Start it once from the new folder.";
    autostart_failed: "Windows не принял изменение автозагрузки", "Windows did not accept the autostart change";
    p_ilvl: "Уровень предмета", "Item Level";
    p_phys: "Физический урон", "Physical Damage";
    p_elem: "Урон от стихий", "Elemental Damage";
    p_fire: "Урон от огня", "Fire Damage";
    p_cold: "Урон от холода", "Cold Damage";
    p_light: "Урон от молнии", "Lightning Damage";
    p_chaos: "Урон хаосом", "Chaos Damage";
    p_crit: "Шанс критического удара", "Critical Hit Chance";
    p_aps: "Атак в секунду", "Attacks per Second";
    p_armour: "Броня", "Armour";
    p_evasion: "Уклонение", "Evasion Rating";
    p_es: "Энергетический щит", "Energy Shield";
    p_block: "Шанс блока", "Block chance";
    p_quality: "Качество", "Quality";
    p_gem_level: "Уровень камня", "Gem level";
    p_area_level: "Уровень области", "Area level";
    p_spirit: "Дух", "Spirit";
    matched_fmt: "Найдено: {}", "Matched: {}";
    category_fmt: "Категория: {}", "Category: {}";
    in_search_fmt: "В поиске {} из {}", "{} of {} in search";
    collapse: "Свернуть", "Collapse";
    expand: "Показать моды", "Show modifiers";
    results_from: "Результаты с", "Results from";
    rarity: "Редкость", "Item Rarity";
    r_normal: "Обычный", "Normal";
    r_magic: "Волшебный", "Magic";
    r_rare: "Редкий", "Rare";
    r_unique: "Уникальный", "Unique";
    roll_usual: "Обычный поиск", "Quick price";
    roll_broad_fmt: "Шире (−{}%)", "Broad (−{}%)";
    total_hint: "Сумма этих модов. Клик: искать по сумме вместо каждого мода", "The sum of these modifiers. Click: search by it instead of each one";
    edit_bounds: "Клик: изменить границы", "Click: edit the bounds";
    tag_explicit: "Явный", "Explicit";
    tag_implicit: "Неявный", "Implicit";
    tag_rune: "Руна", "Rune";
    tag_enchant: "Зачарование", "Enchant";
    tag_crafted: "Мастеровой", "Crafted";
    prop_filter_hint: "Клик: искать от этого числа или нет", "Click: search from this number or not";
}
