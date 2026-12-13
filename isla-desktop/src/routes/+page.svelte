<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";

  type EvLook = { color: { source: "system" | "custom"; day_argb: number; night_argb: number }; icon: { style: string; shape: string; effect: string }; entry?: string };
  type Tab = { id: string; slot: string; label: string; selected: boolean };
  type Snapshot = { mode: "idle" | "mini" | "compact" | "expanded"; tabs: Tab[]; current: { id: string; updated_ms: number; event: Record<string, unknown>; look?: EvLook } | null; queued: number };
  let snapshot = $state<Snapshot>({ mode: "idle", tabs: [], current: null, queued: 0 });
  let themeStyle: HTMLStyleElement;
  let icon = $derived(String(snapshot.current?.event.type ?? "media"));
  let card = $derived((snapshot.current?.event.card as Record<string, unknown> | undefined) ?? {});
  const systemNames: Record<string, [string, string]> = {
    battery: ["Batería", "Batería"], charging: ["Cargando", "Sin cargador"], bluetooth: ["Bluetooth conectado", "Bluetooth desconectado"],
    usb: ["USB conectado", "USB desconectado"], wifi: ["Wi-Fi conectado", "Wi-Fi desconectado"], location: ["Ubicación en uso", "Ubicación libre"],
    power_saver: ["Ahorro de batería activado", "Ahorro de batería desactivado"], unlock: ["Desbloqueado", "Bloqueado"],
    microphone: ["Micrófono en uso", "Micrófono libre"], camera: ["Cámara en uso", "Cámara libre"],
    hotspot: ["Punto de acceso activado", "Punto de acceso desactivado"], vpn: ["VPN activada", "VPN desactivada"], headphones: ["Auriculares conectados", "Auriculares desconectados"],
    sound_mode: ["Modo de sonido", "Modo de sonido"], dnd: ["No molestar activado", "No molestar desactivado"], adaptive_brightness: ["Brillo adaptativo activado", "Brillo adaptativo desactivado"],
    dark_theme: ["Tema oscuro", "Tema claro"], auto_rotate: ["Giro automático activado", "Giro automático desactivado"],
  };
  let systemTitle = $derived.by(() => {
    const e = snapshot.current?.event;
    if (!e || e.type !== "system") return null;
    const names = systemNames[String(e.kind)] ?? ["Aviso del sistema", "Aviso del sistema"];
    const text = e.kind === "battery" && typeof e.value === "number" ? `Batería ${Math.round(e.value)} %` : e.kind === "sound_mode" && e.label ? `Sonido: ${e.label}` : names[e.on ? 0 : 1];
    return text;
  });
  let title = $derived(systemTitle ?? String(snapshot.current?.event.title ?? snapshot.current?.event.label ?? snapshot.current?.event.caller ?? card.title ?? "Isla Burbuja"));
  let subtitle = $derived(icon === "system" ? String(snapshot.current?.event.label ?? "") : String(snapshot.current?.event.artist ?? snapshot.current?.event.body ?? snapshot.current?.event.app ?? card.subtitle ?? card.provider ?? ""));
  const shapeRadius: Record<string, string> = { squircle: "35%", rounded_square: "22%", square: "4px", circle: "50%", organic: "50% 28% 50% 28%", oval: "999px" };
  const effectImage: Record<string, string> = {
    glass: "linear-gradient(135deg, rgba(255,255,255,.45), rgba(255,255,255,.05))",
    soft_glass: "linear-gradient(135deg, rgba(255,255,255,.22), transparent)",
    hologram: "linear-gradient(135deg, rgba(0,229,255,.55), rgba(255,77,255,.55), rgba(255,234,0,.55))",
  };
  const dark = typeof matchMedia === "function" && matchMedia("(prefers-color-scheme: dark)").matches;
  let badgeStyle = $derived.by(() => {
    const l = snapshot.current?.look;
    if (!l) return "";
    const argb = dark ? l.color.night_argb : l.color.day_argb;
    const hex = l.color.source === "system" ? "var(--ib-color-primary)" : "#" + (argb & 0xffffff).toString(16).padStart(6, "0");
    const rgb = l.color.source === "system" ? "" : `${(argb >> 16) & 255}, ${(argb >> 8) & 255}, ${argb & 255}`;
    const tonal = rgb ? `rgba(${rgb}, .22)` : "color-mix(in srgb, var(--ib-color-primary) 22%, transparent)";
    const filled = l.icon.style === "filled";
    const bg = filled ? hex : l.icon.style === "tonal" ? tonal : "transparent";
    const fg = filled ? "var(--ib-color-surface)" : hex;
    const image = l.icon.effect === "hue" ? `linear-gradient(135deg, ${hex}, color-mix(in srgb, ${hex} 40%, #ff4dff))` : effectImage[l.icon.effect];
    return `background-color:${bg};${image ? `background-image:${image};` : ""}color:${fg};border-radius:${shapeRadius[l.icon.shape] ?? "35%"};padding:2px 7px;`;
  });
  let entryName = $derived(snapshot.current?.look?.entry ?? "none");
  let entryColor = $derived.by(() => {
    const c = snapshot.current?.look?.color;
    if (!c || c.source === "system") return "var(--ib-color-primary)";
    return "#" + ((dark ? c.night_argb : c.day_argb) & 0xffffff).toString(16).padStart(6, "0");
  });
  let progress = $derived(Number(snapshot.current?.event.fraction ?? 0));
  let artworks = $state<Record<string, string | null>>({});
  let now = $state(Date.now());
  let media = $derived(snapshot.current?.event.type === "media" ? snapshot.current.event : null);
  let artwork = $derived(media ? (artworks[String(media.app)] ?? null) : null);
  let playing = $derived(Boolean(media?.playing));
  let duration = $derived(Number(media?.duration_ms ?? 0));
  let position = $derived.by(() => {
    if (!media) return 0;
    const base = Number(media.position_ms ?? 0) + (playing ? now - (snapshot.current?.updated_ms ?? now) : 0);
    return Math.max(0, duration > 0 ? Math.min(base, duration) : base);
  });
  let mediaFraction = $derived(duration > 0 ? position / duration : 0);

  // El reloj solo corre mientras se ve la tarjeta de un reproductor sonando.
  $effect(() => {
    if (!(playing && snapshot.mode === "expanded")) return;
    now = Date.now();
    const timer = setInterval(() => now = Date.now(), 250);
    return () => clearInterval(timer);
  });

  const asked = new Set<string>();
  function loadArtworks() {
    void invoke<Record<string, string | null>>("get_artworks").then((all) => { artworks = { ...artworks, ...all }; });
  }
  // Si se muestra un reproductor sin carátula conocida, se pide por si el evento llegó antes que la interfaz.
  $effect(() => {
    const app = media ? String(media.app) : null;
    if (app && artworks[app] === undefined && !asked.has(app)) { asked.add(app); loadArtworks(); }
  });

  // Tarjeta de controles: sliders de volumen y brillo (valores 0..1; null = el SO no lo expone).
  let controls = $derived(icon === "provider" && card.provider === "controls");
  let levels = $state<{ volume: number | null; brightness: number | null }>({ volume: null, brightness: null });
  let hasMedia = $derived(media !== null);
  $effect(() => { if (controls || hasMedia) void invoke<typeof levels>("get_levels").then((value) => levels = value).catch(() => {}); });
  const controlRows = [["brightness", "☀", "Brillo"], ["volume", "🔊", "Volumen"]] as const;
  // Lanzador y portapapeles: listas con buscador, abiertas con Ctrl+Alt+L y Ctrl+Alt+V.
  let launcher = $derived(icon === "provider" && card.provider === "launcher");
  let clipboard = $derived(icon === "provider" && card.provider === "clipboard");
  type LaunchEntry = { id: string; name: string; target: string };
  type ClipEntry = { id: number; text: string; pinned: boolean };
  let query = $state("");
  let launchItems = $state<LaunchEntry[]>([]);
  let clipItems = $state<ClipEntry[]>([]);
  let toolMessage = $state("");
  let adding = $state(false);
  let newName = $state("");
  let newTarget = $state("");
  let settings = $derived(icon === "provider" && card.provider === "settings");
  type Config = { desktop: { shortcuts: Record<string, string> } } & Record<string, unknown>;
  let cfg = $state<Config | null>(null);
  let capturing = $state<string | null>(null);
  const shortcutRows = [["controls", "Controles"], ["launcher", "Lanzador"], ["clipboard", "Portapapeles"], ["settings", "Ajustes"], ["clock", "Hora y fecha"]] as const;
  $effect(() => { if (settings) { toolMessage = ""; capturing = null; void invoke<Config>("get_config").then((value) => cfg = value).catch(() => {}); } });
  const keyNames: Record<string, string> = { Escape: "", Backquote: "`", Minus: "-", Equal: "=", Comma: ",", Period: ".", Slash: "/" };
  async function captureShortcut(event: KeyboardEvent, name: string) {
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") { capturing = null; return; }
    if (["Control", "Alt", "Shift", "Meta"].includes(event.key) || !cfg) return;
    const mods = [event.ctrlKey && "ctrl", event.altKey && "alt", event.shiftKey && "shift", event.metaKey && "super"].filter(Boolean);
    const code = event.code;
    const key = code.startsWith("Key") ? code.slice(3).toLowerCase() : code.startsWith("Digit") ? code.slice(5) : (keyNames[code] ?? code.toLowerCase());
    if (!mods.length || !key) { toolMessage = "Usa al menos un modificador (Ctrl, Alt…)"; return; }
    const next = { ...cfg, desktop: { ...cfg.desktop, shortcuts: { ...cfg.desktop.shortcuts, [name]: [...mods, key].join("+") } } };
    capturing = null;
    try { cfg = await invoke<Config>("set_config", { config: next }); toolMessage = "Atajo guardado"; } catch (error) { toolMessage = String(error); }
  }
  let offset = $state<[number, number]>([0, 0]);
  $effect(() => { if (settings) void invoke<[number, number]>("get_island_offset").then((value) => offset = value).catch(() => {}); });
  async function moveIsland(dx: number, dy: number) {
    try { offset = await invoke<[number, number]>("set_island_offset", { x: offset[0] + dx, y: offset[1] + dy }); toolMessage = "Posición guardada para este monitor"; } catch (error) { toolMessage = String(error); }
  }
  // Pantalla donde aparece la isla: "primary" o el monitor con ese nombre (`desktop.monitor` en la configuración).
  type MonitorInfo = { name: string; width: number; height: number; scale: number; primary: boolean };
  let monitors = $state<MonitorInfo[]>([]);
  $effect(() => { if (settings) void invoke<MonitorInfo[]>("list_monitors").then((list) => monitors = list).catch(() => {}); });
  let monitorLabel = $derived.by(() => {
    const desktop = cfg?.desktop as { monitor?: string; monitor_name?: string } | undefined;
    const index = desktop?.monitor === "named" ? monitors.findIndex((m) => m.name === desktop.monitor_name) : -1;
    return index >= 0 ? `Pantalla ${index + 1} · ${monitors[index].width}×${monitors[index].height}` : "Principal";
  });
  async function cycleMonitor() {
    if (!cfg || monitors.length < 2) return;
    const desktop = cfg.desktop as { monitor?: string; monitor_name?: string };
    const current = desktop.monitor === "named" ? monitors.findIndex((m) => m.name === desktop.monitor_name) : -1;
    const next = current + 1 >= monitors.length ? -1 : current + 1; // -1 = principal
    const choice = next < 0 ? { monitor: "primary", monitor_name: "" } : { monitor: "named", monitor_name: monitors[next].name };
    try {
      cfg = await invoke<Config>("set_config", { config: { ...cfg, desktop: { ...cfg.desktop, ...choice } } });
      offset = await invoke<[number, number]>("get_island_offset");
      toolMessage = "Pantalla guardada";
    } catch (error) { toolMessage = String(error); }
  }
  async function exportConfig() {
    try { toolMessage = (await invoke<boolean>("export_config")) ? "Configuración exportada" : ""; } catch (error) { toolMessage = String(error); }
  }
  async function importConfig() {
    try {
      const value = await invoke<Config | null>("import_config");
      if (value) { cfg = value; toolMessage = "Configuración importada"; }
    } catch (error) { toolMessage = String(error); }
  }
  async function browseTarget() {
    const path = await invoke<string | null>("pick_launch_file").catch(() => null);
    if (path) {
      newTarget = path;
      if (!newName.trim()) newName = (path.split(/[\\/]/).pop() ?? "").replace(/\.[^.]+$/, "");
    }
  }
  async function refreshTools() {
    if (launcher) launchItems = (await invoke<LaunchEntry[]>("launcher_list", { query }).catch(() => []));
    if (clipboard) clipItems = (await invoke<ClipEntry[]>("clipboard_list", { query }).catch(() => []));
  }
  $effect(() => { if (launcher || clipboard) { query = ""; toolMessage = ""; adding = false; } });
  $effect(() => { query; if (launcher || clipboard) void refreshTools(); });
  async function toolAction(command: string, args: Record<string, unknown>, done = "") {
    toolMessage = "";
    try { await invoke(command, args); toolMessage = done; } catch (error) { toolMessage = String(error); }
    await refreshTools();
  }
  async function addLaunch() {
    await toolAction("launcher_add", { name: newName, target: newTarget });
    if (!toolMessage) { adding = false; newName = ""; newTarget = ""; }
  }
  // Comidas: tarjetas con acciones y panel de conexión.
  let comidasCard = $derived(icon === "provider" && card.provider === "comidas");
  let comidasSetup = $derived(icon === "provider" && card.provider === "comidas_setup");
  let lookSetup = $derived(icon === "provider" && card.provider === "look_setup");
  type DayNight = { source: "system" | "custom"; day_argb: number; night_argb: number };
  type Look = {
    appearance: { background: DayNight; border: { enabled: boolean }; shadow: { enabled: boolean }; glow: { enabled: boolean } };
    animation: { expansion: "fruit" | "robot"; bounce: "none" | "normal" | "high" | "max"; duration_percent: number; reduce: boolean };
  };
  const bounceLevels = ["none", "normal", "high", "max"] as const;
  const bounceLabels = { none: "Ninguno", normal: "Normal", high: "Alto", max: "Máx." };
  let look = $state<(Look & Record<string, unknown>) | null>(null);
  $effect(() => { if (lookSetup) { toolMessage = ""; void invoke<Config>("get_config").then((value) => look = value as unknown as Look & Record<string, unknown>).catch(() => {}); } });
  async function saveLook(change: (value: Look) => void) {
    if (!look) return;
    const next = structuredClone($state.snapshot(look)) as Look & Record<string, unknown>;
    change(next);
    try { look = (await invoke("set_config", { config: next })) as Look & Record<string, unknown>; toolMessage = ""; } catch (error) { toolMessage = String(error); }
  }
  // Editor de eventos: 4 pestañas (contenido, icono, color, entrada).
  // Hora y fecha: tarjeta propia (atajo) y hora fija en la cápsula en reposo, según «Siempre visible».
  type Pinned = { clock: boolean; calendar: boolean; torch: boolean; qr: boolean; controls: boolean; launcher: boolean };
  let pinned = $state<Pinned>({ clock: false, calendar: false, torch: true, qr: true, controls: true, launcher: true });
  let clockCard = $derived(icon === "provider" && card.provider === "clock");
  let pinnedSetup = $derived(icon === "provider" && card.provider === "pinned_setup");
  let pinnedCfg = $state<(Record<string, unknown> & { pinned: Pinned }) | null>(null);
  let minute = $state(new Date());
  let timeText = $derived(minute.toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" }));
  let dateText = $derived((() => { const t = minute.toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" }); return t.charAt(0).toLocaleUpperCase("es") + t.slice(1); })());
  // Un solo aviso por minuto, alineado con el reloj; solo mientras se ve la hora.
  $effect(() => {
    if (!pinned.clock && !clockCard) return;
    minute = new Date();
    let timer: ReturnType<typeof setTimeout>;
    const tick = () => { minute = new Date(); timer = setTimeout(tick, 60000 - (Date.now() % 60000) + 50); };
    timer = setTimeout(tick, 60000 - (Date.now() % 60000) + 50);
    return () => clearTimeout(timer);
  });
  function loadPinned() { void invoke<Config>("get_config").then((value) => { pinnedCfg = value as unknown as typeof pinnedCfg; pinned = (value as unknown as { pinned: Pinned }).pinned ?? pinned; }).catch(() => {}); }
  onMount(loadPinned);
  $effect(() => { if (pinnedSetup) { toolMessage = ""; loadPinned(); } });
  async function savePinned(change: (value: Pinned) => void) {
    if (!pinnedCfg) return;
    const next = structuredClone($state.snapshot(pinnedCfg)) as NonNullable<typeof pinnedCfg>;
    change(next.pinned);
    try { pinnedCfg = (await invoke("set_config", { config: next })) as typeof pinnedCfg; pinned = pinnedCfg!.pinned; toolMessage = ""; } catch (error) { toolMessage = String(error); }
  }
  // Calendario del mes: huecos hasta el primer día (semana desde el lunes) y los días.
  let calendarCells = $derived.by(() => {
    const first = new Date(minute.getFullYear(), minute.getMonth(), 1);
    const days = new Date(minute.getFullYear(), minute.getMonth() + 1, 0).getDate();
    return [...Array((first.getDay() + 6) % 7).fill(0), ...Array.from({ length: days }, (_, i) => i + 1)];
  });
  let eventsSetup = $derived(icon === "provider" && card.provider === "events_setup");
  type EvColor = { source: "system" | "custom"; day_argb: number; night_argb: number };
  type Ev = {
    kind: string; enabled: boolean; side: "left" | "right"; threshold_percent: number | null;
    content: { variant: number; animation: string; speed_percent: number };
    icon: { style: string; shape: string; effect: string };
    color: EvColor; entry: string;
  };
  const opt = (pairs: [string, string][]) => pairs;
  const evLabels: Record<string, string> = {
    charge_started: "Carga iniciada", charge_stopped: "Carga detenida", battery_low: "Batería baja",
    power_saver_on: "Ahorro de energía activado", power_saver_off: "Ahorro de energía desactivado",
    wifi_connected: "Wi-Fi conectado", wifi_disconnected: "Wi-Fi desconectado",
    hotspot_on: "Punto de acceso activado", hotspot_off: "Punto de acceso desactivado",
    vpn_on: "VPN activada", vpn_off: "VPN desactivada", bluetooth_on: "Bluetooth activado", bluetooth_off: "Bluetooth desactivado",
    headphones_connected: "Auriculares conectados", headphones_disconnected: "Auriculares desconectados",
    location_on: "Ubicación activada", location_off: "Ubicación desactivada", device_unlocked: "Dispositivo desbloqueado",
    sound_mode_changed: "Modo de sonido", dnd_on: "No molestar activado", dnd_off: "No molestar desactivado",
    adaptive_brightness_on: "Brillo adaptativo activado", adaptive_brightness_off: "Brillo adaptativo desactivado",
    dark_theme_changed: "Tema oscuro", auto_rotate_on: "Giro automático activado", auto_rotate_off: "Giro automático desactivado",
    usb_connected: "USB conectado", usb_disconnected: "USB desconectado", peripheral_battery: "Batería de periféricos",
    microphone_in_use: "Micrófono en uso", camera_in_use: "Cámara en uso",
  };
  const contentAnims = opt([["fixed", "Fijo"], ["motion", "Movimiento"], ["struck", "Percusión"]]);
  const iconStyles = opt([["filled", "Relleno"], ["tonal", "Tonal"], ["simple", "Simple"]]);
  const iconShapes = opt([["squircle", "Squircle"], ["rounded_square", "Cuadrado redondeado"], ["square", "Cuadrado"], ["circle", "Círculo"], ["organic", "Orgánica"], ["oval", "Óvalo"]]);
  const iconEffects = opt([["normal", "Normal"], ["glass", "Cristal"], ["soft_glass", "Cristal suave"], ["hue", "Tono"], ["hologram", "Holograma"]]);
  const entryAnims = opt([["none", "Ninguna"], ["sparks", "Chispas"], ["radar", "Radar"], ["ripple", "Ondas"], ["halo", "Halo"], ["pixels", "Píxeles"], ["glyph", "Glifos"], ["vice", "Vice"], ["gemini", "Géminis"], ["halftone", "Semitono"], ["outline", "Contorno"]]);
  const evTabs = ["Contenido", "Icono", "Color", "Entrada"];
  let evCfg = $state<(Record<string, unknown> & { events: Ev[] }) | null>(null);
  let evKind = $state("charge_started");
  let evTab = $state(0);
  let ev = $derived(evCfg?.events.find((e) => e.kind === evKind) ?? null);
  $effect(() => { if (eventsSetup) { toolMessage = ""; void invoke<Config>("get_config").then((value) => evCfg = value as unknown as typeof evCfg).catch(() => {}); } });
  async function saveEvent(change: (value: Ev) => void) {
    if (!evCfg) return;
    const next = structuredClone($state.snapshot(evCfg)) as NonNullable<typeof evCfg>;
    const target = next.events.find((e) => e.kind === evKind);
    if (!target) return;
    change(target);
    try { evCfg = (await invoke("set_config", { config: next })) as typeof evCfg; toolMessage = ""; } catch (error) { toolMessage = String(error); }
  }
  async function previewEvent() {
    if (!ev) return;
    if (!ev.enabled) { toolMessage = "Activa el evento para verlo"; return; }
    try { await invoke("preview_event", { kind: evKind }); toolMessage = "Evento mostrado: pulsa su pestaña si no lo ves"; } catch (error) { toolMessage = String(error); }
  }
  const argbToHex = (argb: number) => "#" + (argb & 0xffffff).toString(16).padStart(6, "0");
  const hexToArgb = (hex: string, previous: number) => (((previous >>> 24) || 0xff) * 0x1000000 + parseInt(hex.slice(1), 16)) >>> 0;
  type ComidasSettings = { enabled: boolean; url: string; key: string; app_url: string };
  type ComidasStatus = { settings: ComidasSettings; signed_in: boolean; email: string; message: string };
  let cs = $state<ComidasStatus | null>(null);
  let csForm = $state<ComidasSettings>({ enabled: false, url: "", key: "", app_url: "" });
  let csEmail = $state("");
  let csSecret = $state("");
  let csMethod = $state<"password" | "code">("password");
  let csCodeSent = $state(false);
  let csBusy = $state(false);
  $effect(() => { if (comidasSetup) { toolMessage = ""; csCodeSent = false; csSecret = ""; void invoke<ComidasStatus>("comidas_status").then((v) => { cs = v; csForm = { ...v.settings }; csEmail = v.email; }).catch(() => {}); } });
  async function csRun(fn: () => Promise<ComidasStatus | void>, done = "") {
    csBusy = true; toolMessage = "";
    try { const v = await fn(); if (v) cs = v; toolMessage = done; } catch (error) { toolMessage = String(error); }
    csBusy = false;
  }
  const csSave = () => csRun(() => invoke<ComidasStatus>("comidas_save_settings", { settings: csForm }), "Guardado");
  const csConnect = () => csRun(async () => { const v = await invoke<ComidasStatus>("comidas_connect", { appUrl: csForm.app_url }); csForm = { ...v.settings }; return v; }, "Conectado: ahora inicia sesión");
  const csDisconnect = () => csRun(async () => { await invoke("comidas_sign_out"); const v = await invoke<ComidasStatus>("comidas_save_settings", { settings: { enabled: false, url: "", key: "", app_url: csForm.app_url } }); csForm = { ...v.settings }; return v; });
  const csSendCode = () => csRun(async () => { await invoke("comidas_send_code", { email: csEmail }); csCodeSent = true; }, "Código enviado al correo");
  const csSignIn = () => csRun(async () => { const v = await invoke<ComidasStatus>("comidas_sign_in", { email: csEmail, secretValue: csSecret, method: csMethod }); csSecret = ""; return v; }, "Sesión iniciada");
  const csSignOut = () => csRun(() => invoke<ComidasStatus>("comidas_sign_out"), "Sesión cerrada");
  async function cardAction(event: Event, id: string) {
    event.stopPropagation();
    try { toolMessage = (await invoke<string>("comidas_action", { action: id })) ?? ""; } catch (error) { toolMessage = String(error); }
  }
  let appVolumes = $state<{ name: string; volume: number }[]>([]);
  $effect(() => { if (controls) void invoke<typeof appVolumes>("get_app_volumes").then((apps) => appVolumes = apps).catch(() => {}); });
  function setAppVolume(name: string, value: number) {
    const app = appVolumes.find((a) => a.name === name);
    if (app) app.volume = value;
    void invoke("set_app_volume", { name, value }).catch(() => {});
  }
  function setLevel(kind: "volume" | "brightness", value: number) {
    levels[kind] = value;
    void invoke("set_level", { kind, value }).catch(() => {});
  }

  function clock(ms: number) {
    const total = Math.floor(ms / 1000);
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = String(total % 60).padStart(2, "0");
    return hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}:${seconds}` : `${minutes}:${seconds}`;
  }
  function control(event: Event, action: string, positionMs?: number) {
    event.stopPropagation();
    void invoke("media_control", { action, positionMs, app: media ? String(media.app) : undefined });
  }
  function seek(event: MouseEvent) {
    event.stopPropagation();
    if (duration <= 0) return;
    const bar = event.currentTarget as HTMLElement;
    const rect = bar.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
    void invoke("media_control", { action: "seek", positionMs: Math.round(ratio * duration), app: media ? String(media.app) : undefined });
  }

  onMount(() => {
    themeStyle = document.createElement("style");
    document.head.append(themeStyle);
    const stops: Array<() => void> = [];
    let disposed = false;
    const keep = (stop: () => void) => (disposed ? stop() : stops.push(stop));
    listen<Snapshot>("island://snapshot", (event) => snapshot = event.payload).then(keep);
    listen("island://clipboard", () => { if (clipboard) void refreshTools(); }).then(keep);
    listen<{ app: string; art: string | null }>("island://artwork", (event) => artworks[event.payload.app] = event.payload.art).then(keep);
    listen<string>("island://theme", (event) => themeStyle.textContent = event.payload).then(keep);
    invoke<string>("get_theme").then((value) => themeStyle.textContent = value);
    loadArtworks();
    invoke<Snapshot>("get_snapshot").then((value) => snapshot = value);
    return () => { disposed = true; stops.forEach((stop) => stop()); themeStyle.remove(); };
  });

  let dir = $state(1);
  function selectTab(event: Event, id: string) {
    event.stopPropagation();
    const from = snapshot.tabs.findIndex((t) => t.selected);
    const to = snapshot.tabs.findIndex((t) => t.id === id);
    dir = to >= from ? 1 : -1;
    void invoke<Snapshot>("island_select", { id }).then((value) => snapshot = value);
  }
  function step(event: Event, input: "next" | "previous") {
    event.stopPropagation();
    dir = input === "next" ? 1 : -1;
    void invoke<Snapshot>("island_input", { input }).then((value) => snapshot = value);
  }
  function tabIcon(tab: Tab) {
    const name = tab.label.toLocaleLowerCase("es");
    if (tab.id.startsWith("media:")) return "♫";
    if (tab.slot === "call") return "☎";
    if (tab.slot === "notification") return "●";
    if (tab.slot === "progress") return "↓";
    if (name.startsWith("micro")) return "🎙";
    if (name.startsWith("cámara")) return "📷";
    if (name === "bluetooth") return "ᛒ";
    if (name === "usb") return "⏏";
    if (name === "batería" || name === "carga") return "🔋";
    return "•";
  }
  // Desplegada, la isla solo se cierra al sacar el ratón: un clic suelto no debe contraerla.
  function tapIsland() { if (snapshot.mode !== "expanded") send("tap"); }
  function send(input: string) { void invoke("island_input", { input }).then((value) => snapshot = value as Snapshot); }
</script>

<svelte:head><title>Isla Burbuja</title></svelte:head>

<div class="island" class:expanded={snapshot.mode === "expanded"} class:compact={snapshot.mode === "compact"} class:mini={snapshot.mode === "mini"} onmouseenter={() => send("hover_enter")} onmouseleave={() => send("hover_leave")} onclick={tapIsland} onkeydown={(event) => event.key === "Enter" && tapIsland()} tabindex="0" role="button" aria-label="Isla Burbuja" aria-live="polite">
  <div class="capsule" aria-hidden="true">{#if pinned.clock}<em class="clock">{timeText}</em>{:else}<span></span>{/if}</div>
  {#if snapshot.mode === "mini"}<div class="indicator" aria-label="Hay contenido activo"></div>{/if}
  {#if snapshot.current && snapshot.mode === "compact"}
    <div class="compact-content"><span class="icon" style={badgeStyle}>{icon === "media" ? "♫" : icon === "call" ? "☎" : "●"}</span><span>{title}</span>{#if entryName !== "none"}{#key snapshot.current?.updated_ms}<span class="entry entry-{entryName}" style="--entry-color:{entryColor}" aria-hidden="true"></span>{/key}{/if}</div>
  {/if}
  {#if snapshot.current && snapshot.mode === "expanded"}
    <section class="card" class:media={media !== null}>
      {#key snapshot.current.id}
      <div class="body" in:fly={{ x: dir * 44, duration: 260, easing: cubicOut }}>
      {#if media}
        <div class="art">{#if artwork}<img src={artwork} alt="" />{:else}♫{/if}</div>
        <div class="content">
          <div class="media-head">
            <p class="eyebrow">{String(media.app ?? "REPRODUCIENDO").toLocaleUpperCase("es")}</p>
            {#if levels.volume !== null}
              <div class="vol-mini" role="presentation" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}><span aria-hidden="true">{levels.volume === 0 ? "🔇" : "🔊"}</span>
                <input type="range" min="0" max="1" step="0.01" aria-label="Volumen" value={levels.volume} oninput={(e) => setLevel("volume", e.currentTarget.valueAsNumber)} /></div>
            {/if}
          </div>
          <h1>{title}</h1><p class="subtitle">{subtitle}</p>
          <div class="seek" role="slider" tabindex="-1" aria-label="Posición" aria-valuemin="0" aria-valuemax={duration} aria-valuenow={position} onclick={seek} onkeydown={() => {}}>
            <span style={`transform: scaleX(${mediaFraction})`}></span>
          </div>
          <div class="transport">
            <span class="time">{clock(position)}</span>
            <button type="button" aria-label="Anterior" onclick={(e) => control(e, "previous")}>⏮</button>
            <button type="button" class="main" aria-label={playing ? "Pausar" : "Reproducir"} onclick={(e) => control(e, "play_pause")}>{playing ? "⏸" : "▶"}</button>
            <button type="button" aria-label="Siguiente" onclick={(e) => control(e, "next")}>⏭</button>
            <span class="time">{duration > 0 ? clock(duration) : "--:--"}</span>
          </div>
        </div>
      {:else if controls}
        <div class="content sliders" onclick={(e) => e.stopPropagation()} onkeydown={() => {}} role="presentation">
          {#each controlRows as [kind, glyph, label]}
            <label class="slider-row"><span aria-hidden="true">{glyph}</span>
              {#if levels[kind] === null}<span class="na">{label} no disponible</span>
              {:else}<input type="range" min="0" max="1" step="0.01" aria-label={label} value={levels[kind]} oninput={(e) => setLevel(kind, e.currentTarget.valueAsNumber)} /><span class="pct">{Math.round((levels[kind] ?? 0) * 100)}</span>{/if}
            </label>
          {/each}
          {#each appVolumes as app (app.name)}
            <label class="slider-row app-row"><span class="app-name" title={app.name}>{app.name}</span>
              <input type="range" min="0" max="1" step="0.01" aria-label={`Volumen de ${app.name}`} value={app.volume} oninput={(e) => setAppVolume(app.name, e.currentTarget.valueAsNumber)} /><span class="pct">{Math.round(app.volume * 100)}</span>
            </label>
          {/each}
        </div>
      {:else if launcher}
        <div class="content tool" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="presentation">
          <input class="search" placeholder="Buscar programa o script…" aria-label="Buscar en el lanzador" bind:value={query} />
          {#each launchItems as item (item.id)}
            <div class="tool-row"><button class="tool-main" title={item.target} onclick={() => toolAction("launcher_launch", { id: item.id })}>{item.name}</button><button class="tool-x" aria-label={`Quitar ${item.name}`} onclick={() => toolAction("launcher_remove", { id: item.id })}>✕</button></div>
          {:else}<span class="na">{query ? "Sin resultados" : "Aún no hay entradas"}</span>{/each}
          {#if adding}
            <input class="search" placeholder="Nombre" aria-label="Nombre" bind:value={newName} />
            <div class="tool-row"><button class="tool-main" title={newTarget} onclick={browseTarget}>{newTarget || "Examinar…"}</button></div>
            <div class="tool-row"><button class="tool-main" onclick={addLaunch}>Guardar</button><button class="tool-x" aria-label="Cancelar" onclick={() => adding = false}>✕</button></div>
          {:else}<button class="tool-add" onclick={() => adding = true}>＋ Añadir</button>{/if}
          {#if toolMessage}<span class="na">{toolMessage}</span>{/if}
        </div>
      {:else if settings}
        <div class="content tool" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="presentation">
          {#each shortcutRows as [name, label]}
            <div class="tool-row"><span class="app-name">{label}</span>
              <button class="tool-main" onclick={() => { capturing = name; toolMessage = ""; }} onkeydown={(e) => capturing === name && void captureShortcut(e, name)} onblur={() => { if (capturing === name) capturing = null; }}>{capturing === name ? "Pulsa el atajo… (Esc cancela)" : (cfg?.desktop.shortcuts[name] ?? "…")}</button></div>
          {/each}
          {#if monitors.length > 1}
            <div class="tool-row"><span class="app-name">Pantalla</span><button class="tool-main" title="Cambia la pantalla donde aparece la isla" onclick={cycleMonitor}>{monitorLabel}</button></div>
          {/if}
          <div class="tool-row"><span class="app-name">Posición {offset[0]}, {offset[1]}</span>
            <button class="tool-main" onclick={() => moveIsland(-4, 0)}>◀</button><button class="tool-main" onclick={() => moveIsland(4, 0)}>▶</button><button class="tool-main" onclick={() => moveIsland(0, -4)}>▲</button><button class="tool-main" onclick={() => moveIsland(0, 4)}>▼</button></div>
          <div class="tool-row"><button class="tool-main" onclick={() => invoke("open_panel", { id: "look_setup", title: "Apariencia" })}>Apariencia y animaciones…</button></div>
          <div class="tool-row"><button class="tool-main" onclick={() => invoke("open_panel", { id: "events_setup", title: "Eventos" })}>Eventos…</button></div>
          <div class="tool-row"><button class="tool-main" onclick={() => invoke("open_panel", { id: "pinned_setup", title: "Siempre visible" })}>Siempre visible…</button></div>
          <div class="tool-row"><button class="tool-main" onclick={() => invoke("open_panel", { id: "comidas_setup", title: "Comidas" })}>Comidas…</button></div>
          <div class="tool-row"><button class="tool-main" onclick={exportConfig}>Exportar configuración</button><button class="tool-main" onclick={importConfig}>Importar</button></div>
          {#if toolMessage}<span class="na">{toolMessage}</span>{/if}
        </div>
      {:else if clockCard}
        <div class="content clock-row">
          <div class="clock-text"><h1>{timeText}</h1><p class="subtitle">{dateText}</p></div>
          {#if pinned.calendar}
            <div class="cal" aria-label="Calendario del mes">
              {#each ["L", "M", "X", "J", "V", "S", "D"] as d}<span class="head">{d}</span>{/each}
              {#each calendarCells as day}<span class:today={day === minute.getDate()}>{day || ""}</span>{/each}
            </div>
          {/if}
        </div>
      {:else if pinnedSetup}
        <div class="content tool" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="presentation">
          {#if pinnedCfg}
            <div class="tool-row"><span class="app-name">Hora en la cápsula</span><button class="tool-main" onclick={() => savePinned((v) => v.clock = !v.clock)}>{pinnedCfg.pinned.clock ? "Sí" : "No"}</button></div>
            <div class="tool-row"><span class="app-name">Calendario del mes</span><button class="tool-main" onclick={() => savePinned((v) => v.calendar = !v.calendar)}>{pinnedCfg.pinned.calendar ? "Sí" : "No"}</button></div>
            <span class="na">La tarjeta de hora y fecha se abre con su atajo (Ctrl+Alt+H).</span>
          {/if}
          {#if toolMessage}<span class="na">{toolMessage}</span>{/if}
        </div>
      {:else if lookSetup}
        <div class="content tool" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="presentation">
          {#if look}
            <div class="tool-row"><span class="app-name">Fondo</span>
              <button class="tool-main" onclick={() => saveLook((v) => v.appearance.background.source = v.appearance.background.source === "system" ? "custom" : "system")}>{look.appearance.background.source === "system" ? "Del tema" : "Propio"}</button>
              {#if look.appearance.background.source === "custom"}
                <input type="color" aria-label="Color de día" value={argbToHex(look.appearance.background.day_argb)} onchange={(e) => saveLook((v) => v.appearance.background.day_argb = hexToArgb(e.currentTarget.value, v.appearance.background.day_argb))} />
                <input type="color" aria-label="Color de noche" value={argbToHex(look.appearance.background.night_argb)} onchange={(e) => saveLook((v) => v.appearance.background.night_argb = hexToArgb(e.currentTarget.value, v.appearance.background.night_argb))} />
              {/if}</div>
            <div class="tool-row">
              <button class="tool-main" onclick={() => saveLook((v) => v.appearance.border.enabled = !v.appearance.border.enabled)}>Borde: {look.appearance.border.enabled ? "sí" : "no"}</button>
              <button class="tool-main" onclick={() => saveLook((v) => v.appearance.shadow.enabled = !v.appearance.shadow.enabled)}>Sombra: {look.appearance.shadow.enabled ? "sí" : "no"}</button>
              <button class="tool-main" onclick={() => saveLook((v) => v.appearance.glow.enabled = !v.appearance.glow.enabled)}>Glow: {look.appearance.glow.enabled ? "sí" : "no"}</button></div>
            <div class="tool-row"><span class="app-name">Expansión</span>
              <button class="tool-main" onclick={() => saveLook((v) => v.animation.expansion = v.animation.expansion === "fruit" ? "robot" : "fruit")}>{look.animation.expansion === "fruit" ? "Como una fruta" : "Como un robot"}</button></div>
            <div class="tool-row"><span class="app-name">Rebote</span>
              <button class="tool-main" onclick={() => saveLook((v) => v.animation.bounce = bounceLevels[(bounceLevels.indexOf(v.animation.bounce) + 1) % bounceLevels.length])}>{bounceLabels[look.animation.bounce]}</button></div>
            <div class="tool-row"><span class="app-name">Duración {look.animation.duration_percent}%</span>
              <button class="tool-main" onclick={() => saveLook((v) => v.animation.duration_percent = Math.max(25, v.animation.duration_percent - 10))}>−</button>
              <button class="tool-main" onclick={() => saveLook((v) => v.animation.duration_percent = Math.min(300, v.animation.duration_percent + 10))}>+</button></div>
            <div class="tool-row"><button class="tool-main" onclick={() => saveLook((v) => v.animation.reduce = !v.animation.reduce)}>Disminuir animaciones: {look.animation.reduce ? "sí" : "no"}</button></div>
          {/if}
          {#if toolMessage}<span class="na">{toolMessage}</span>{/if}
        </div>
      {:else if eventsSetup}
        <div class="content tool" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="presentation">
          {#if evCfg}
            <div class="tool-row">
              <select class="tool-main" aria-label="Evento" bind:value={evKind}>
                {#each evCfg.events as e (e.kind)}<option value={e.kind}>{evLabels[e.kind] ?? e.kind}{e.enabled ? "" : " (desactivado)"}</option>{/each}
              </select>
              {#if ev}<button class="tool-main" onclick={() => saveEvent((v) => v.enabled = !v.enabled)}>{ev.enabled ? "Activado" : "Desactivado"}</button>{/if}
              {#if ev}<button class="tool-main" onclick={previewEvent}>Animar</button>{/if}
            </div>
            <div class="tool-row">
              {#each evTabs as t, i}<button class="tool-main" aria-pressed={evTab === i} onclick={() => evTab = i}>{evTab === i ? "● " : ""}{t}</button>{/each}
            </div>
            {#if ev}
              {#if evTab === 0}
                <div class="tool-row"><span class="app-name">Lado</span>
                  <button class="tool-main" onclick={() => saveEvent((v) => v.side = v.side === "left" ? "right" : "left")}>{ev.side === "left" ? "Izquierda" : "Derecha"}</button></div>
                <div class="tool-row"><span class="app-name">Variante {ev.content.variant}</span>
                  <button class="tool-main" onclick={() => saveEvent((v) => v.content.variant = Math.max(0, v.content.variant - 1))}>−</button>
                  <button class="tool-main" onclick={() => saveEvent((v) => v.content.variant = Math.min(15, v.content.variant + 1))}>+</button></div>
                <div class="tool-row"><span class="app-name">Movimiento</span>
                  <select class="tool-main" aria-label="Movimiento" value={ev.content.animation} onchange={(e) => saveEvent((v) => v.content.animation = e.currentTarget.value)}>{#each contentAnims as [k, l]}<option value={k}>{l}</option>{/each}</select></div>
                <div class="tool-row"><span class="app-name">Velocidad {ev.content.speed_percent}%</span>
                  <button class="tool-main" onclick={() => saveEvent((v) => v.content.speed_percent = Math.max(25, v.content.speed_percent - 25))}>−</button>
                  <button class="tool-main" onclick={() => saveEvent((v) => v.content.speed_percent = Math.min(300, v.content.speed_percent + 25))}>+</button></div>
                {#if ev.kind === "battery_low"}
                  <div class="tool-row"><span class="app-name">Aviso al {ev.threshold_percent ?? 5}%</span>
                    <button class="tool-main" onclick={() => saveEvent((v) => v.threshold_percent = Math.max(1, (v.threshold_percent ?? 5) - 1))}>−</button>
                    <button class="tool-main" onclick={() => saveEvent((v) => v.threshold_percent = Math.min(100, (v.threshold_percent ?? 5) + 1))}>+</button></div>
                {/if}
              {:else if evTab === 1}
                <div class="tool-row"><span class="app-name">Estilo</span>
                  <select class="tool-main" aria-label="Estilo" value={ev.icon.style} onchange={(e) => saveEvent((v) => v.icon.style = e.currentTarget.value)}>{#each iconStyles as [k, l]}<option value={k}>{l}</option>{/each}</select></div>
                <div class="tool-row"><span class="app-name">Forma</span>
                  <select class="tool-main" aria-label="Forma" value={ev.icon.shape} onchange={(e) => saveEvent((v) => v.icon.shape = e.currentTarget.value)}>{#each iconShapes as [k, l]}<option value={k}>{l}</option>{/each}</select></div>
                <div class="tool-row"><span class="app-name">Efecto</span>
                  <select class="tool-main" aria-label="Efecto" value={ev.icon.effect} onchange={(e) => saveEvent((v) => v.icon.effect = e.currentTarget.value)}>{#each iconEffects as [k, l]}<option value={k}>{l}</option>{/each}</select></div>
              {:else if evTab === 2}
                <div class="tool-row"><span class="app-name">Color</span>
                  <button class="tool-main" onclick={() => saveEvent((v) => v.color.source = v.color.source === "system" ? "custom" : "system")}>{ev.color.source === "system" ? "Del tema" : "Propio"}</button>
                  {#if ev.color.source === "custom"}
                    <input type="color" aria-label="Color de día" value={argbToHex(ev.color.day_argb)} onchange={(e) => saveEvent((v) => v.color.day_argb = hexToArgb(e.currentTarget.value, v.color.day_argb))} />
                    <input type="color" aria-label="Color de noche" value={argbToHex(ev.color.night_argb)} onchange={(e) => saveEvent((v) => v.color.night_argb = hexToArgb(e.currentTarget.value, v.color.night_argb))} />
                  {/if}</div>
              {:else}
                <div class="tool-row"><span class="app-name">Al dispararse</span>
                  <select class="tool-main" aria-label="Animación de entrada" value={ev.entry} onchange={(e) => saveEvent((v) => v.entry = e.currentTarget.value)}>{#each entryAnims as [k, l]}<option value={k}>{l}</option>{/each}</select></div>
              {/if}
            {/if}
          {/if}
          {#if toolMessage}<span class="na">{toolMessage}</span>{/if}
        </div>
      {:else if comidasSetup}
        <div class="content tool" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="presentation">
          {#if !cs?.settings.url}
            <span class="na">1 · Dirección de tu PWA de Comidas</span>
            <input class="search" placeholder="https://mi-comidas.example" aria-label="Dirección de la PWA" bind:value={csForm.app_url} onkeydown={(e) => e.key === "Enter" && void csConnect()} />
            <div class="tool-row"><button class="tool-main" disabled={csBusy || !csForm.app_url} onclick={csConnect}>{csBusy ? "Conectando…" : "Conectar"}</button></div>
            <details><summary class="na">Avanzado</summary>
              <input class="search" placeholder="URL de Supabase" aria-label="URL de Supabase" bind:value={csForm.url} />
              <input class="search" placeholder="Clave publicable" aria-label="Clave publicable" bind:value={csForm.key} />
              <div class="tool-row"><button class="tool-main" disabled={csBusy} onclick={() => { csForm.enabled = true; void csSave(); }}>Guardar manualmente</button></div>
            </details>
          {:else if !cs?.signed_in}
            <span class="na">2 · Inicia sesión con tu cuenta de Comidas</span>
            <input class="search" type="email" placeholder="Correo" aria-label="Correo" bind:value={csEmail} />
            <div class="tool-row">
              <button class="tool-main" class:on={csMethod === "password"} onclick={() => csMethod = "password"}>Contraseña</button>
              <button class="tool-main" class:on={csMethod === "code"} onclick={() => csMethod = "code"}>Código por correo</button>
            </div>
            {#if csMethod === "code" && !csCodeSent}
              <div class="tool-row"><button class="tool-main" disabled={csBusy || !csEmail} onclick={csSendCode}>Enviar código</button></div>
            {:else}
              <input class="search" type={csMethod === "password" ? "password" : "text"} placeholder={csMethod === "password" ? "Contraseña" : "Código del correo"} aria-label="Contraseña o código" bind:value={csSecret} onkeydown={(e) => e.key === "Enter" && void csSignIn()} />
              <div class="tool-row"><button class="tool-main" disabled={csBusy || !csEmail || !csSecret} onclick={csSignIn}>Iniciar sesión</button></div>
            {/if}
            <div class="tool-row"><button class="tool-x" onclick={csDisconnect}>Cambiar de PWA</button></div>
          {:else}
            <span class="na">✓ Conectado como {cs.email}</span>
            <div class="tool-row"><button class="tool-main" disabled={csBusy} onclick={csSignOut}>Cerrar sesión</button><button class="tool-x" onclick={csDisconnect}>Desconectar</button></div>
          {/if}
          {#if toolMessage || cs?.message}<span class="na">{toolMessage || cs?.message}</span>{/if}
        </div>
      {:else if comidasCard}
        <div class="content">
          <p class="eyebrow">COMIDAS</p><h1>{title}</h1><p class="subtitle">{subtitle}</p>
          <div class="tool-row card-actions">
            {#each (card.actions as { id: string; label: string }[] | undefined) ?? [] as a (a.id)}
              <button class="tool-main" onpointerdown={(e) => e.stopPropagation()} onclick={(e) => cardAction(e, a.id)}>{a.label}</button>
            {/each}
          </div>
          {#if toolMessage}<span class="na">{toolMessage}</span>{/if}
        </div>
      {:else if clipboard}
        <div class="content tool" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="presentation">
          <input class="search" placeholder="Buscar en el historial…" aria-label="Buscar en el portapapeles" bind:value={query} />
          {#each clipItems as item (item.id)}
            <div class="tool-row"><button class="tool-main" title={item.text} onclick={() => toolAction("clipboard_copy", { id: item.id }, "Copiado")}>{item.pinned ? "📌 " : ""}{item.text.replace(/\s+/g, " ").slice(0, 60)}</button><button class="tool-x" aria-label="Fijar" onclick={() => toolAction("clipboard_pin", { id: item.id })}>📌</button><button class="tool-x" aria-label="Quitar" onclick={() => toolAction("clipboard_remove", { id: item.id })}>✕</button></div>
          {:else}<span class="na">{query ? "Sin resultados" : "El historial está vacío"}</span>{/each}
          <button class="tool-add" onclick={() => toolAction("clipboard_clear", {})}>Vaciar (conserva fijados)</button>
          {#if toolMessage}<span class="na">{toolMessage}</span>{/if}
        </div>
      {:else}
      <div class="icon large">{icon === "call" ? "☎" : icon === "notification" ? "●" : "↗"}</div>
      <div class="content"><p class="eyebrow">{icon === "call" ? "LLAMADA" : icon === "notification" ? "NOTIFICACIÓN" : icon === "system" ? "SISTEMA" : icon === "provider" ? String(card.provider ?? "PROVEEDOR").toLocaleUpperCase("es") : "EN CURSO"}</p><h1>{title}</h1><p class="subtitle">{subtitle}</p>
        {#if icon === "progress" || card.progress !== undefined}<div class="progress"><span style={`transform: scaleX(${Math.max(0, Math.min(1, Number(card.progress ?? progress)))})`}></span></div>{/if}
      </div>
      {/if}
      </div>
      {/key}
      {#if snapshot.tabs.length > 1}
        <div class="tabs" role="tablist" aria-label="Fuentes activas">
          {#each snapshot.tabs as tab (tab.id)}
            <button type="button" role="tab" class="tab" class:on={tab.selected} aria-selected={tab.selected} onpointerdown={(e) => selectTab(e, tab.id)} onclick={(e) => e.stopPropagation()}>
              <span class="tab-icon" aria-hidden="true">{tabIcon(tab)}</span><span class="tab-label">{tab.label}</span>
            </button>
          {/each}
        </div>
        <button type="button" class="arrow prev" aria-label="Fuente anterior" onpointerdown={(e) => step(e, "previous")} onclick={(e) => e.stopPropagation()}>‹</button>
        <button type="button" class="arrow next" aria-label="Fuente siguiente" onpointerdown={(e) => step(e, "next")} onclick={(e) => e.stopPropagation()}>›</button>
      {/if}
    </section>
  {/if}
</div>

<style>
  :global(*) { box-sizing: border-box; }
  :global(html, body) { width: 420px; height: 200px; margin: 0; overflow: hidden; background: transparent !important; color: var(--ib-color-on-surface); font-family: Inter, ui-sans-serif, system-ui, sans-serif; }
  :global(body) { user-select: none; }
  .island { position: relative; width: 420px; height: 200px; margin: 0 auto; display: flex; justify-content: center; align-items: flex-start; contain: layout paint; }
  .capsule { pointer-events: none; position: absolute; z-index: 2; top: 0; width: 180px; height: 36px; border-radius: 0 0 20px 20px; background: var(--ib-bg, var(--ib-color-surface-container-highest)); box-shadow: var(--ib-box-shadow, none); transition: transform var(--ib-spring-spatial-default-ms) var(--ib-spring-spatial-default), opacity var(--ib-spring-effects-default-ms) var(--ib-spring-effects-default); }
  .content.clock-row { flex-direction: row; align-items: center; gap: 14px; }
  .clock-text { flex: 1; min-width: 0; }
  .cal { display: grid; grid-template-columns: repeat(7, 20px); grid-auto-rows: 15px; font-size: 10px; line-height: 15px; text-align: center; }
  .cal .head { color: var(--ib-color-on-surface-variant); }
  .cal .today { border-radius: 50%; background: var(--ib-color-primary); color: var(--ib-color-surface); }
  .capsule .clock { display: block; font-style: normal; font-size: 13px; line-height: 36px; text-align: center; color: var(--ib-color-on-surface); }
  .capsule span { display: block; width: 32px; height: 4px; margin: 8px auto; border-radius: 10px; background: var(--ib-color-primary); }
  .card { position: absolute; top: 0; left: 10px; width: 400px; height: 180px; display: flex; align-items: center; gap: 18px; padding: 52px 44px 16px; background: var(--ib-bg, var(--ib-color-surface-container)); border: var(--ib-border-width, 1px) solid var(--ib-border-color, var(--ib-color-outline-variant)); border-radius: 0 0 28px 28px; box-shadow: var(--ib-box-shadow, 0 16px 38px color-mix(in srgb, var(--ib-color-shadow) 30%, transparent)); opacity: 0; transform: translateY(-12px) scale(.96); transform-origin: top center; transition: transform var(--ib-spring-spatial-default-ms) var(--ib-spring-spatial-default), opacity var(--ib-spring-effects-default-ms) var(--ib-spring-effects-default); }
  .expanded .card { opacity: 1; transform: translateY(0) scale(1); }
  .expanded .capsule { opacity: 0; transform: translateY(-8px); }
  .compact .capsule, .mini .capsule { opacity: 0; transform: translateY(-8px); }
  .compact-content { display: flex; align-items: center; gap: 10px; max-width: 290px; margin-top: 6px; padding: 9px 18px; border-radius: 0 0 18px 18px; background: var(--ib-bg, var(--ib-color-surface-container)); box-shadow: var(--ib-box-shadow, none); color: var(--ib-color-on-surface); }
  .compact-content { position: relative; }
  .entry { position: absolute; inset: 0; border-radius: inherit; overflow: hidden; pointer-events: none; animation-duration: 700ms; animation-fill-mode: forwards; animation-timing-function: ease-out; }
  .entry-sparks { background: radial-gradient(circle, var(--entry-color) 0 2px, transparent 3px) 0 0 / 22px 22px; animation-name: entry-burst; }
  .entry-radar { background: conic-gradient(from 0deg, transparent 0 75%, var(--entry-color)); animation-name: entry-spin; animation-timing-function: linear; }
  .entry-ripple::before, .entry-ripple::after { content: ""; position: absolute; left: 50%; top: 50%; width: 20px; height: 20px; margin: -10px; border: 2px solid var(--entry-color); border-radius: 50%; animation: entry-ring 700ms ease-out forwards; }
  .entry-ripple::after { animation-delay: 140ms; opacity: 0; }
  .entry-halo { background: radial-gradient(circle, var(--entry-color), transparent 70%); animation-name: entry-pulse; }
  .entry-pixels { background: repeating-conic-gradient(var(--entry-color) 0 25%, transparent 0 50%) 0 0 / 10px 10px; animation-name: entry-fade; animation-timing-function: steps(6); }
  .entry-glyph::before { content: "●"; position: absolute; left: 50%; top: 50%; color: var(--entry-color); font-size: 20px; transform: translate(-50%, -50%); animation: entry-glyph 700ms ease-out forwards; }
  .entry-vice { background: linear-gradient(110deg, transparent 20%, #ff2ea6 40%, #00e5ff 60%, transparent 80%) -100% 0 / 300% 100%; animation-name: entry-sweep; }
  .entry-gemini { background: linear-gradient(110deg, transparent 15%, #4285f4 35%, #9b72cb 55%, #d96570 75%, transparent 90%) -100% 0 / 300% 100%; animation-name: entry-sweep; }
  .entry-halftone { background: radial-gradient(circle, var(--entry-color) 0 30%, transparent 32%) 0 0 / 12px 12px; animation-name: entry-burst; }
  .entry-outline { box-shadow: inset 0 0 0 4px var(--entry-color); animation-name: entry-outline; }
  @keyframes entry-burst { from { transform: scale(0.3); opacity: 1; } to { transform: scale(1.6); opacity: 0; } }
  @keyframes entry-spin { from { transform: rotate(0deg); opacity: 0.9; } to { transform: rotate(360deg); opacity: 0; } }
  @keyframes entry-ring { from { transform: scale(0.2); opacity: 0.9; } to { transform: scale(12); opacity: 0; } }
  @keyframes entry-pulse { 0% { opacity: 0; transform: scale(0.6); } 40% { opacity: 0.8; } 100% { opacity: 0; transform: scale(1.3); } }
  @keyframes entry-fade { from { opacity: 0.8; } to { opacity: 0; } }
  @keyframes entry-glyph { from { transform: translate(-50%, -50%) scale(1); opacity: 1; } to { transform: translate(-50%, -50%) scale(6); opacity: 0; } }
  @keyframes entry-sweep { from { background-position: 100% 0; opacity: 0.9; } to { background-position: -100% 0; opacity: 0; } }
  @keyframes entry-outline { from { opacity: 1; box-shadow: inset 0 0 0 6px var(--entry-color); } to { opacity: 0; box-shadow: inset 0 0 0 0 var(--entry-color); } }
  @media (prefers-reduced-motion: reduce) { .entry { display: none; } }
  .compact-content > span:not(.entry):not(.icon) { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .indicator { pointer-events: none; position: absolute; top: 8px; width: 36px; height: 8px; border-radius: 9px; background: var(--ib-color-primary); }
  .icon { width: 28px; height: 28px; flex: 0 0 auto; display: grid; place-items: center; color: var(--ib-color-on-primary-container); background: var(--ib-color-primary-container); border-radius: 50%; }
  .large { width: 64px; height: 64px; font-size: 30px; border-radius: 18px; }
  .content { min-width: 0; flex: 1; display: flex; flex-direction: column; justify-content: center; }
  .eyebrow { margin: 0 0 7px; color: var(--ib-color-primary); font-size: 9px; letter-spacing: .16em; font-weight: 700; }
  h1 { margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 20px; letter-spacing: -.03em; }
  .subtitle { margin: 4px 0 0; color: var(--ib-color-on-surface-variant); font-size: 13px; }
  .progress { height: 4px; margin-top: 10px; overflow: hidden; border-radius: 4px; background: var(--ib-color-surface-container-highest); }
  .progress span { display: block; width: 100%; height: 100%; transform-origin: left center; background: var(--ib-color-primary); }
  .art { width: 96px; height: 96px; align-self: center; flex: 0 0 auto; display: grid; place-items: center; overflow: hidden; font-size: 30px; border-radius: 16px; color: var(--ib-color-on-primary-container); background: var(--ib-color-primary-container); }
  .art img { width: 100%; height: 100%; object-fit: cover; }
  .media .subtitle { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .seek { height: 14px; margin-top: 6px; padding: 5px 0; box-sizing: border-box; border-radius: 4px; background: var(--ib-color-surface-container-highest); background-clip: content-box; cursor: pointer; overflow: hidden; }
  .seek span { display: block; width: 100%; height: 4px; border-radius: 4px; transform-origin: left center; background: var(--ib-color-primary); }
  .transport { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
  .transport button { width: 30px; height: 30px; display: grid; place-items: center; border: 0; border-radius: 50%; background: transparent; color: var(--ib-color-on-surface); font-size: 14px; cursor: pointer; }
  .transport button:hover { background: var(--ib-color-surface-container-highest); }
  .transport .main { background: var(--ib-color-primary); color: var(--ib-color-on-primary); }
  .time { min-width: 40px; text-align: center; color: var(--ib-color-on-surface-variant); font-size: 11px; font-variant-numeric: tabular-nums; }
  .sliders { gap: 10px; }
  .media-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .media-head .eyebrow { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .vol-mini { display: flex; align-items: center; gap: 4px; font-size: 12px; flex: none; }
  .vol-mini input { width: 84px; height: 14px; accent-color: var(--ib-color-primary); cursor: pointer; }
  .slider-row { display: flex; align-items: center; gap: 12px; font-size: 16px; }
  .slider-row input { flex: 1; min-width: 0; accent-color: var(--ib-color-primary); cursor: pointer; }
  .pct { min-width: 30px; text-align: right; color: var(--ib-color-on-surface-variant); font-size: 12px; font-variant-numeric: tabular-nums; }
  .app-name { width: 64px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; color: var(--ib-color-on-surface-variant); }
  /* Todas las tarjetas miden lo mismo: lo que no cabe se desplaza con la rueda o la barra. */
  .tool, .sliders { justify-content: flex-start; max-height: 112px; overflow-y: auto; padding-right: 6px; scrollbar-width: thin; scrollbar-color: var(--ib-color-primary) transparent; }
  .tool { gap: 6px; }
  .search { width: 100%; box-sizing: border-box; padding: 6px 10px; border-radius: 10px; border: 1px solid var(--ib-color-outline, #888); background: transparent; color: inherit; font-size: 13px; }
  .tool-row { display: flex; gap: 4px; align-items: center; }
  .tool-main { flex: 1; min-width: 0; text-align: left; padding: 5px 10px; border-radius: 10px; border: 0; background: color-mix(in srgb, var(--ib-color-primary) 18%, transparent); color: inherit; font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; }
  .tool-x, .tool-add { border: 0; background: transparent; color: var(--ib-color-on-surface-variant); font-size: 12px; cursor: pointer; padding: 4px 6px; }
  .card-actions { margin-top: 8px; flex-wrap: wrap; }
  .tool-main.on { background: var(--ib-color-primary); color: var(--ib-color-on-primary); }
  .na { color: var(--ib-color-on-surface-variant); font-size: 13px; }
  .tabs { position: absolute; top: 6px; left: 50%; max-width: 392px; transform: translateX(-50%); display: flex; align-items: stretch; gap: 3px; padding: 3px; border-radius: 20px; background: var(--ib-color-surface-container-highest); }
  .tab { flex: 1 1 auto; min-width: 44px; max-width: 120px; height: 32px; display: flex; align-items: center; justify-content: center; gap: 5px; padding: 0 12px; border: 0; border-radius: 16px; background: transparent; color: var(--ib-color-on-surface-variant); font-size: 12px; cursor: pointer; }
  .tab:hover { color: var(--ib-color-on-surface); background: color-mix(in srgb, var(--ib-color-primary) 14%, transparent); }
  .tab.on { background: var(--ib-color-primary); color: var(--ib-color-on-primary); }
  .arrow { position: absolute; top: 96px; width: 30px; height: 56px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 15px; background: color-mix(in srgb, var(--ib-color-surface-container-highest) 80%, transparent); color: var(--ib-color-on-surface); font-size: 22px; line-height: 1; cursor: pointer; }
  .arrow.prev { left: 6px; } .arrow.next { right: 6px; }
  .body { flex: 1; min-width: 0; display: flex; align-items: center; gap: 16px; }
  .arrow:hover { background: color-mix(in srgb, var(--ib-color-primary) 22%, transparent); }
  .tab > span { pointer-events: none; }
  .tab-icon { width: 16px; display: inline-grid; place-items: center; font-size: 13px; line-height: 1; }
  .tab-label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  @media (prefers-reduced-motion: reduce) { *, *::before, *::after { transition-duration: 0.01ms !important; } }
</style>
