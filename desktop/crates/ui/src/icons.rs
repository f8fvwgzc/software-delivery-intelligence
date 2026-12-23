//! The Lucide icons (ISC) SDI uses, by what they stand for here. One idea has one icon in the whole
//! app: a proposal is always a light bulb, an approval always a stamp.

use gpui_component::Icon;

macro_rules! icons {
    ($($(#[$meta:meta])* $name:ident = $file:literal,)*) => {
        $($(#[$meta])* pub fn $name() -> Icon {
            Icon::default().path(concat!("icons/", $file, ".svg"))
        })*

        /// Every file, for the test that they exist.
        #[cfg(test)]
        const FILES: &[&str] = &[$(concat!("icons/", $file, ".svg"),)*];
    };
}

icons! {
    // Places.
    home = "layout-dashboard",
    projects = "folder-git-2",
    delivery = "rocket",
    reviews = "git-pull-request-arrow",
    knowledge = "library-big",
    settings = "settings",
    overview = "layout-dashboard",
    activity = "activity",
    system = "server-cog",
    connect = "plug",
    understanding = "scan-search",
    architecture = "network",
    code = "code-xml",
    dependencies = "package",
    security = "shield-alert",
    delivery_stats = "chart-column",
    pipeline = "workflow",
    applications = "boxes",
    proposals = "lightbulb",
    documents = "file-text",
    diagrams = "shapes",
    executions = "circle-play",
    approvals = "stamp",
    pull_request = "git-pull-request",
    patterns = "blocks",
    decisions = "scale",
    search = "search",
    members = "users",
    privacy = "database",
    policies = "shield-check",
    registries = "container",
    clusters = "ship-wheel",
    secrets = "key-round",
    audit = "scroll-text",
    trust = "badge-check",
    release = "tag",
    environment = "cloud-upload",

    // Things.
    alert = "triangle-alert",
    info = "info",
    bot = "bot",
    branch = "git-branch",
    build = "hammer",
    bug = "bug",
    calendar = "calendar",
    clock = "clock",
    commit = "git-commit-horizontal",
    cpu = "cpu",
    dollar = "circle-dollar-sign",
    file = "file",
    file_code = "file-code",
    file_diff = "file-diff",
    folder = "folder",
    folder_open = "folder-open",
    gauge = "gauge",
    globe = "globe",
    hash = "hash",
    heart = "heart-pulse",
    history = "rotate-ccw-clock",
    image = "image",
    inbox = "inbox",
    language = "braces",
    layers = "layers",
    link = "link",
    list = "list",
    list_checks = "list-checks",
    lock = "lock",
    message = "message-square",
    merge = "git-merge",
    model = "sparkles",
    monitor = "monitor",
    moon = "moon",
    puzzle = "puzzle",
    question = "circle-question-mark",
    repository = "book-marked",
    sun = "sun",
    table = "table-2",
    target = "target",
    terminal = "terminal",
    timer = "timer",
    unlock = "lock-open",
    user = "user",
    webhook = "webhook",
    wrench = "wrench",

    // States.
    ok = "circle-check",
    failed = "circle-x",
    pending = "circle-dashed",
    paused = "circle-pause",
    stopped = "circle-stop",
    skipped = "circle-minus",
    dot = "circle-dot",
    offline = "unplug",

    // Actions.
    add = "plus",
    back = "chevron-left",
    forward = "chevron-right",
    down = "chevron-down",
    up = "chevron-up",
    expand = "chevrons-up-down",
    arrow_right = "arrow-right",
    arrow_left = "arrow-left",
    arrow_up_right = "arrow-up-right",
    check = "check",
    close = "x",
    copy = "copy",
    delete = "trash",
    download = "download",
    edit = "pencil",
    external = "external-link",
    filter = "list-filter",
    fit = "maximize",
    minus = "minus",
    more = "ellipsis",
    play = "play",
    refresh = "refresh-cw",
    reply = "reply",
    rollback = "undo-2",
    save = "save",
    send = "send-horizontal",
    sidebar = "panel-left",
    sign_out = "log-out",
    stop = "square",
    sync = "refresh-ccw-dot",
    upload = "upload",
    view = "eye",
    zoom_in = "zoom-in",
    zoom_out = "zoom-out",
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource as _;

    #[test]
    fn every_icon_is_in_the_bundle() {
        for file in super::FILES {
            let found = gpui_kit_assets::AllAssets.load(file).ok().flatten();
            assert!(found.is_some(), "{file} is no Lucide icon of this version");
        }
    }
}
