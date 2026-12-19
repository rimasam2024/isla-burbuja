<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import Icon from "$lib/Icon.svelte";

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
  const controlRows = [["brightness", "sun", "Brillo"], ["volume", "volume", "Volumen"]] as const;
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
    return index >= 0 ? `Pantalla ${index + 1} (${monitors[index].width}×${monitors[index].height})` : "Principal";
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
    appearance: { background: DayNight; surface: { mode: "solid" | "translucent" | "transparent"; opacity_percent: number }; border: { enabled: boolean }; shadow: { enabled: boolean }; glow: { enabled: boolean } };
    animation: { expansion: "fruit" | "robot"; bounce: "none" | "normal" | "high" | "max"; duration_percent: number; reduce: boolean };
  };
  const surfaceModes = [["solid", "Opaco"], ["translucent", "Translúcido"], ["transparent", "Transparente"]] as const;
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
  const opt = (pairs: [string, string][]) => pairs;
  // Temas: el color semilla genera todos los colores de la isla (botones, barras, iconos).
  let themeSetup = $derived(icon === "provider" && card.provider === "theme_setup");
  type ThemeCfg = { mode: "system" | "light" | "dark"; color_source: "system" | "custom"; custom_seed_argb: number; variant: string; contrast: number };
  let themeCfg = $state<(Record<string, unknown> & { theme: ThemeCfg }) | null>(null);
  const themePresets = [["Violeta", 0xff6750a4], ["Océano", 0xff0b79d0], ["Menta", 0xff1b9e77], ["Ámbar", 0xffe0a100], ["Rosa", 0xffd6336c], ["Grafito", 0xff5f6b7a]] as const;
  const themeModes = [["system", "Sistema"], ["light", "Claro"], ["dark", "Oscuro"]] as const;
  const themeVariants = opt([["tonal_spot", "Suave"], ["vibrant", "Vibrante"], ["expressive", "Expresivo"], ["neutral", "Neutro"], ["monochrome", "Monocromo"], ["fidelity", "Fiel al color"]]);
  $effect(() => { if (themeSetup) { toolMessage = ""; void invoke<Config>("get_config").then((value) => themeCfg = value as unknown as typeof themeCfg).catch(() => {}); } });
  async function saveTheme(change: (value: ThemeCfg) => void) {
    if (!themeCfg) return;
    const next = structuredClone($state.snapshot(themeCfg)) as NonNullable<typeof themeCfg>;
    change(next.theme);
    try { themeCfg = (await invoke("set_config", { config: next })) as typeof themeCfg; toolMessage = ""; } catch (error) { toolMessage = String(error); }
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
    if (tab.id.startsWith("media:")) return "note";
    if (tab.slot === "call") return "phone";
    if (tab.slot === "notification") return "bell";
    if (tab.slot === "progress") return "download";
    if (name.startsWith("micro")) return "mic";
    if (name.startsWith("cámara")) return "camera";
    if (name === "bluetooth") return "bluetooth";
    if (name === "usb") return "usb";
    if (name === "batería" || name === "carga") return "battery";
    if (name.startsWith("wi-fi")) return "wifi";
    if (name.startsWith("auricular")) return "headphones";
    return "dot";
  }
  // Icono de la tarjeta según su origen (llamada, multimedia, aviso del sistema…).
  const systemIcons: Record<string, string> = { battery: "battery", charging: "battery", bluetooth: "bluetooth", usb: "usb", wifi: "wifi", microphone: "mic", camera: "camera", headphones: "headphones" };
  let cardIcon = $derived.by(() => {
    if (icon === "media") return "note";
    if (icon === "call") return "phone";
    if (icon === "notification") return "bell";
    if (icon === "progress") return "download";
    if (icon === "system") return systemIcons[String(snapshot.current?.event.kind)] ?? "dot";
    return icon === "provider" ? "dot" : "arrow";
  });
  // Al cerrarse, la tarjeta se recoge hacia la cápsula (al abrirse lo hace la animación `unfold` del CSS).
  function collapse(_node: Element, { duration = 180 } = {}) {
    const calm = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
    return { duration: calm ? 0 : duration, easing: cubicOut, css: (t: number) => `clip-path: inset(0 ${(1 - t) * 50}% ${(1 - t) * 100}% ${(1 - t) * 50}% round 0 0 32px 32px); opacity: ${Math.min(1, t * 2)};` };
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
    <div class="compact-content"><span class="icon" style={badgeStyle}><Icon name={cardIcon} size={15} /></span><span class="compact-title">{title}</span>{#if entryName !== "none"}{#key snapshot.current?.updated_ms}<span class="entry entry-{entryName}" style="--entry-color:{entryColor}" aria-hidden="true"></span>{/key}{/if}</div>
  {/if}
  {#if snapshot.current && snapshot.mode === "expanded"}
    <section class="card" class:media={media !== null} out:collapse={{ duration: 180 }}>
      {#key snapshot.current.id}
      <div class="body" in:fly={{ x: dir * 44, duration: 260, easing: cubicOut }}>
      {#if media}
        <div class="art" class:paused={!playing}>{#if artwork}<img src={artwork} alt="" />{:else}<Icon name="note" size={34} />{/if}</div>
        <div class="content">
          <div class="media-head">
            <p class="source"><span class="eq" class:on={playing} aria-hidden="true"><i></i><i></i><i></i><i></i></span><span class="source-name">{String(media.app ?? "Reproduciendo")}</span></p>
            {#if levels.volume !== null}
              <div class="vol-mini" role="presentation" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}><Icon name={levels.volume === 0 ? "mute" : "volume"} size={15} />
                <input type="range" min="0" max="1" step="0.01" aria-label="Volumen" value={levels.volume} style={`--p:${levels.volume * 100}%`} oninput={(e) => setLevel("volume", e.currentTarget.valueAsNumber)} /></div>
            {/if}
          </div>
          <h1>{title}</h1><p class="subtitle">{subtitle}</p>
          <div class="timeline">
            <span class="time">{clock(position)}</span>
            <div class="seek" role="slider" tabindex="-1" aria-label="Posición" aria-valuemin="0" aria-valuemax={duration} aria-valuenow={position} onclick={seek} onkeydown={() => {}}>
              <span style={`transform: scaleX(${mediaFraction})`}></span>
            </div>
            <span class="time">{duration > 0 ? clock(duration) : "--:--"}</span>
          </div>
          <div class="transport">
            <button type="button" aria-label="Anterior" onclick={(e) => control(e, "previous")}><Icon name="prev" size={18} /></button>
            <button type="button" class="main" aria-label={playing ? "Pausar" : "Reproducir"} onclick={(e) => control(e, "play_pause")}><Icon name={playing ? "pause" : "play"} size={20} /></button>
            <button type="button" aria-label="Siguiente" onclick={(e) => control(e, "next")}><Icon name="next" size={18} /></button>
          </div>
        </div>
      {:else if controls}
        <div class="content sliders" onclick={(e) => e.stopPropagation()} onkeydown={() => {}} role="presentation">
          {#each controlRows as [kind, glyph, label]}
            <label class="slider-row"><span class="slider-icon" aria-hidden="true"><Icon name={glyph} size={18} /></span>
              {#if levels[kind] === null}<span class="na">{label} no disponible</span>
              {:else}<input type="range" min="0" max="1" step="0.01" aria-label={label} value={levels[kind]} style={`--p:${(levels[kind] ?? 0) * 100}%`} oninput={(e) => setLevel(kind, e.currentTarget.valueAsNumber)} /><span class="pct">{Math.round((levels[kind] ?? 0) * 100)}</span>{/if}
            </label>
          {/each}
          {#each appVolumes as app (app.name)}
            <label class="slider-row app-row"><span class="app-name" title={app.name}>{app.name}</span>
              <input type="range" min="0" max="1" step="0.01" aria-label={`Volumen de ${app.name}`} value={app.volume} style={`--p:${app.volume * 100}%`} oninput={(e) => setAppVolume(app.name, e.currentTarget.valueAsNumber)} /><span class="pct">{Math.round(app.volume * 100)}</span>
            </label>
          {/each}
        </div>
      {:else if launcher}
        <div class="content tool" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="presentation">
          <input class="search" placeholder="Buscar programa o script…" aria-label="Buscar en el lanzador" bind:value={query} />
          {#each launchItems as item (item.id)}
            <div class="tool-row"><button class="tool-main" title={item.target} onclick={() => toolAction("launcher_launch", { id: item.id })}>{item.name}</button><button class="tool-x" aria-label={`Quitar ${item.name}`} onclick={() => toolAction("launcher_remove", { id: item.id })}><Icon name="x" size={13} /></button></div>
          {:else}<span class="na">{query ? "Sin resultados" : "Aún no hay entradas"}</span>{/each}
          {#if adding}
            <input class="search" placeholder="Nombre" aria-label="Nombre" bind:value={newName} />
            <div class="tool-row"><button class="tool-main" title={newTarget} onclick={browseTarget}>{newTarget || "Examinar…"}</button></div>
            <div class="tool-row"><button class="tool-main" onclick={addLaunch}>Guardar</button><button class="tool-x" aria-label="Cancelar" onclick={() => adding = false}><Icon name="x" size={13} /></button></div>
          {:else}<button class="tool-add" onclick={() => adding = true}><Icon name="plus" size={13} />Añadir</button>{/if}
          {#if toolMessage}<span class="na">{toolMessage}</span>{/if}
        </div>
      {:else if settings}
        <div class="content tool" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="presentation">
          {#each shortcutRows as [name, label]}
            <div class="tool-row"><span class="app-name">{label}</span>
              <button class="tool-main keys" onclick={() => { capturing = name; toolMessage = ""; }} onkeydown={(e) => capturing === name && void captureShortcut(e, name)} onblur={() => { if (capturing === name) capturing = null; }}>{#if capturing === name}<span class="hint">Pulsa el atajo… (Esc cancela)</span>{:else}{#each (cfg?.desktop.shortcuts[name] ?? "…").split("+") as k}<kbd>{k}</kbd>{/each}{/if}</button></div>
          {/each}
          {#if monitors.length > 1}
            <div class="tool-row"><span class="app-name">Pantalla</span><button class="tool-main" title="Cambia la pantalla donde aparece la isla" onclick={cycleMonitor}>{monitorLabel}</button></div>
          {/if}
          <div class="tool-row"><span class="app-name">Posición {offset[0]}, {offset[1]}</span>
            <button class="tool-main step" aria-label="Mover a la izquierda" onclick={() => moveIsland(-4, 0)}><Icon name="left" size={14} /></button><button class="tool-main step" aria-label="Mover a la derecha" onclick={() => moveIsland(4, 0)}><Icon name="right" size={14} /></button><button class="tool-main step" aria-label="Mover arriba" onclick={() => moveIsland(0, -4)}><Icon name="up" size={14} /></button><button class="tool-main step" aria-label="Mover abajo" onclick={() => moveIsland(0, 4)}><Icon name="down" size={14} /></button></div>
          <div class="tool-row"><button class="tool-main nav" onclick={() => invoke("open_panel", { id: "theme_setup", title: "Temas" })}>Temas y color de los botones…</button></div>
          <div class="tool-row"><button class="tool-main nav" onclick={() => invoke("open_panel", { id: "look_setup", title: "Apariencia" })}>Apariencia y animaciones…</button></div>
          <div class="tool-row"><button class="tool-main nav" onclick={() => invoke("open_panel", { id: "events_setup", title: "Eventos" })}>Eventos…</button></div>
          <div class="tool-row"><button class="tool-main nav" onclick={() => invoke("open_panel", { id: "pinned_setup", title: "Siempre visible" })}>Siempre visible…</button></div>
          <div class="tool-row"><button class="tool-main nav" onclick={() => invoke("open_panel", { id: "comidas_setup", title: "Comidas" })}>Comidas…</button></div>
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
            <div class="tool-row"><span class="app-name">Hora en la cápsula</span><button class="switch" role="switch" aria-checked={pinnedCfg.pinned.clock} aria-label="Hora en la cápsula" onclick={() => savePinned((v) => v.clock = !v.clock)}></button></div>
            <div class="tool-row"><span class="app-name">Calendario del mes</span><button class="switch" role="switch" aria-checked={pinnedCfg.pinned.calendar} aria-label="Calendario del mes" onclick={() => savePinned((v) => v.calendar = !v.calendar)}></button></div>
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
            <div class="tool-row segmented" role="group" aria-label="Superficie">
              {#each surfaceModes as [mode, label] (mode)}
                <button class="tool-main seg" class:on={look.appearance.surface.mode === mode} aria-pressed={look.appearance.surface.mode === mode} onclick={() => saveLook((v) => v.appearance.surface.mode = mode)}>{label}</button>
              {/each}</div>
            {#if look.appearance.surface.mode === "translucent"}
              <div class="tool-row"><span class="app-name">Opacidad</span>
                <input type="range" min="20" max="95" step="5" value={look.appearance.surface.opacity_percent} style={`--p:${(look.appearance.surface.opacity_percent - 20) / 0.75}%`} aria-label="Opacidad del fondo" onchange={(e) => saveLook((v) => v.appearance.surface.opacity_percent = Number(e.currentTarget.value))} />
                <span class="na">{look.appearance.surface.opacity_percent}%</span></div>
            {/if}
            <div class="tool-row">
              <button class="tool-main chip" class:on={look.appearance.border.enabled} aria-pressed={look.appearance.border.enabled} onclick={() => saveLook((v) => v.appearance.border.enabled = !v.appearance.border.enabled)}>Borde</button>
              <button class="tool-main chip" class:on={look.appearance.shadow.enabled} aria-pressed={look.appearance.shadow.enabled} onclick={() => saveLook((v) => v.appearance.shadow.enabled = !v.appearance.shadow.enabled)}>Sombra</button>
              <button class="tool-main chip" class:on={look.appearance.glow.enabled} aria-pressed={look.appearance.glow.enabled} onclick={() => saveLook((v) => v.appearance.glow.enabled = !v.appearance.glow.enabled)}>Brillo</button></div>
            <div class="tool-row"><span class="app-name">Expansión</span>
              <button class="tool-main" onclick={() => saveLook((v) => v.animation.expansion = v.animation.expansion === "fruit" ? "robot" : "fruit")}>{look.animation.expansion === "fruit" ? "Como una fruta" : "Como un robot"}</button></div>
            <div class="tool-row"><span class="app-name">Rebote</span>
              <button class="tool-main" onclick={() => saveLook((v) => v.animation.bounce = bounceLevels[(bounceLevels.indexOf(v.animation.bounce) + 1) % bounceLevels.length])}>{bounceLabels[look.animation.bounce]}</button></div>
            <div class="tool-row"><span class="app-name">Duración {look.animation.duration_percent}%</span>
              <button class="tool-main mini" aria-label="Menos" onclick={() => saveLook((v) => v.animation.duration_percent = Math.max(25, v.animation.duration_percent - 10))}>−</button>
              <button class="tool-main mini" aria-label="Más" onclick={() => saveLook((v) => v.animation.duration_percent = Math.min(300, v.animation.duration_percent + 10))}>+</button></div>
            <div class="tool-row"><span class="app-name wide">Disminuir animaciones</span><button class="switch" role="switch" aria-checked={look.animation.reduce} aria-label="Disminuir animaciones" onclick={() => saveLook((v) => v.animation.reduce = !v.animation.reduce)}></button></div>
          {/if}
          {#if toolMessage}<span class="na">{toolMessage}</span>{/if}
        </div>
      {:else if themeSetup}
        <div class="content tool" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="presentation">
          {#if themeCfg}
            <div class="swatches" role="radiogroup" aria-label="Tema de color">
              <button class="swatch system" role="radio" aria-checked={themeCfg.theme.color_source === "system"} aria-label="Color del sistema" title="Del sistema" onclick={() => saveTheme((v) => v.color_source = "system")}></button>
              {#each themePresets as [name, seed]}
                <button class="swatch" role="radio" aria-checked={themeCfg.theme.color_source === "custom" && themeCfg.theme.custom_seed_argb === seed} aria-label={name} title={name} style={`--swatch:${argbToHex(seed)}`} onclick={() => saveTheme((v) => { v.color_source = "custom"; v.custom_seed_argb = seed; })}></button>
              {/each}
              <input type="color" aria-label="Color propio" title="Color propio" value={argbToHex(themeCfg.theme.custom_seed_argb)} onchange={(e) => saveTheme((v) => { v.color_source = "custom"; v.custom_seed_argb = hexToArgb(e.currentTarget.value, v.custom_seed_argb); })} />
            </div>
            <div class="tool-row segmented" role="radiogroup" aria-label="Modo">
              {#each themeModes as [k, l]}<button class="tool-main seg" class:on={themeCfg.theme.mode === k} role="radio" aria-checked={themeCfg.theme.mode === k} onclick={() => saveTheme((v) => v.mode = k)}>{l}</button>{/each}
            </div>
            <div class="tool-row"><span class="app-name">Estilo</span>
              <select class="tool-main" aria-label="Estilo del color" value={themeCfg.theme.variant} onchange={(e) => saveTheme((v) => v.variant = e.currentTarget.value)}>{#each themeVariants as [k, l]}<option value={k}>{l}</option>{/each}</select></div>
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
              {#if ev}<button class="switch" role="switch" aria-checked={ev.enabled} aria-label="Evento activado" onclick={() => saveEvent((v) => v.enabled = !v.enabled)}></button>{/if}
              {#if ev}<button class="tool-main" onclick={previewEvent}>Animar</button>{/if}
            </div>
            <div class="tool-row segmented" role="tablist" aria-label="Secciones del evento">
              {#each evTabs as t, i}<button class="tool-main seg" class:on={evTab === i} role="tab" aria-selected={evTab === i} onclick={() => evTab = i}>{t}</button>{/each}
            </div>
            {#if ev}
              {#if evTab === 0}
                <div class="tool-row"><span class="app-name">Lado</span>
                  <button class="tool-main" onclick={() => saveEvent((v) => v.side = v.side === "left" ? "right" : "left")}>{ev.side === "left" ? "Izquierda" : "Derecha"}</button></div>
                <div class="tool-row"><span class="app-name">Variante {ev.content.variant}</span>
                  <button class="tool-main mini" aria-label="Menos" onclick={() => saveEvent((v) => v.content.variant = Math.max(0, v.content.variant - 1))}>−</button>
                  <button class="tool-main mini" aria-label="Más" onclick={() => saveEvent((v) => v.content.variant = Math.min(15, v.content.variant + 1))}>+</button></div>
                <div class="tool-row"><span class="app-name">Movimiento</span>
                  <select class="tool-main" aria-label="Movimiento" value={ev.content.animation} onchange={(e) => saveEvent((v) => v.content.animation = e.currentTarget.value)}>{#each contentAnims as [k, l]}<option value={k}>{l}</option>{/each}</select></div>
                <div class="tool-row"><span class="app-name">Velocidad {ev.content.speed_percent}%</span>
                  <button class="tool-main mini" aria-label="Menos" onclick={() => saveEvent((v) => v.content.speed_percent = Math.max(25, v.content.speed_percent - 25))}>−</button>
                  <button class="tool-main mini" aria-label="Más" onclick={() => saveEvent((v) => v.content.speed_percent = Math.min(300, v.content.speed_percent + 25))}>+</button></div>
                {#if ev.kind === "battery_low"}
                  <div class="tool-row"><span class="app-name">Aviso al {ev.threshold_percent ?? 5}%</span>
                    <button class="tool-main mini" aria-label="Menos" onclick={() => saveEvent((v) => v.threshold_percent = Math.max(1, (v.threshold_percent ?? 5) - 1))}>−</button>
                    <button class="tool-main mini" aria-label="Más" onclick={() => saveEvent((v) => v.threshold_percent = Math.min(100, (v.threshold_percent ?? 5) + 1))}>+</button></div>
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
            <span class="na">Paso 1 de 2: dirección de tu PWA de Comidas</span>
            <input class="search" placeholder="https://mi-comidas.example" aria-label="Dirección de la PWA" bind:value={csForm.app_url} onkeydown={(e) => e.key === "Enter" && void csConnect()} />
            <div class="tool-row"><button class="tool-main" disabled={csBusy || !csForm.app_url} onclick={csConnect}>{csBusy ? "Conectando…" : "Conectar"}</button></div>
            <details><summary class="na">Avanzado</summary>
              <input class="search" placeholder="URL de Supabase" aria-label="URL de Supabase" bind:value={csForm.url} />
              <input class="search" placeholder="Clave publicable" aria-label="Clave publicable" bind:value={csForm.key} />
              <div class="tool-row"><button class="tool-main" disabled={csBusy} onclick={() => { csForm.enabled = true; void csSave(); }}>Guardar manualmente</button></div>
            </details>
          {:else if !cs?.signed_in}
            <span class="na">Paso 2 de 2: inicia sesión con tu cuenta de Comidas</span>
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
            <span class="na ok"><Icon name="check" size={14} />Conectado como {cs.email}</span>
            <div class="tool-row"><button class="tool-main" disabled={csBusy} onclick={csSignOut}>Cerrar sesión</button><button class="tool-x" onclick={csDisconnect}>Desconectar</button></div>
          {/if}
          {#if toolMessage || cs?.message}<span class="na">{toolMessage || cs?.message}</span>{/if}
        </div>
      {:else if comidasCard}
        <div class="content">
          <h1>{title}</h1><p class="subtitle">{subtitle}</p>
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
            <div class="tool-row"><button class="tool-main" title={item.text} onclick={() => toolAction("clipboard_copy", { id: item.id }, "Copiado")}>{item.text.replace(/\s+/g, " ").slice(0, 60)}</button><button class="tool-x" class:on={item.pinned} aria-label={item.pinned ? "Quitar de fijados" : "Fijar"} aria-pressed={item.pinned} onclick={() => toolAction("clipboard_pin", { id: item.id })}><Icon name="pin" size={14} /></button><button class="tool-x" aria-label="Quitar" onclick={() => toolAction("clipboard_remove", { id: item.id })}><Icon name="x" size={13} /></button></div>
          {:else}<span class="na">{query ? "Sin resultados" : "El historial está vacío"}</span>{/each}
          <button class="tool-add" onclick={() => toolAction("clipboard_clear", {})}>Vaciar (conserva fijados)</button>
          {#if toolMessage}<span class="na">{toolMessage}</span>{/if}
        </div>
      {:else}
      <div class="icon large"><Icon name={cardIcon} size={30} /></div>
      <div class="content"><h1>{title}</h1><p class="subtitle">{subtitle}</p>
        {#if icon === "progress" || card.progress !== undefined}<div class="progress"><span style={`transform: scaleX(${Math.max(0, Math.min(1, Number(card.progress ?? progress)))})`}></span></div>{/if}
      </div>
      {/if}
      </div>
      {/key}
      {#if snapshot.tabs.length > 1}
        <div class="tabs" role="tablist" aria-label="Fuentes activas">
          {#each snapshot.tabs as tab (tab.id)}
            <button type="button" role="tab" class="tab" class:on={tab.selected} aria-selected={tab.selected} onpointerdown={(e) => selectTab(e, tab.id)} onclick={(e) => e.stopPropagation()}>
              <span class="tab-icon" aria-hidden="true"><Icon name={tabIcon(tab)} size={14} /></span><span class="tab-label">{tab.label}</span>
            </button>
          {/each}
        </div>
        <button type="button" class="arrow prev" aria-label="Fuente anterior" onpointerdown={(e) => step(e, "previous")} onclick={(e) => e.stopPropagation()}><Icon name="left" size={16} /></button>
        <button type="button" class="arrow next" aria-label="Fuente siguiente" onpointerdown={(e) => step(e, "next")} onclick={(e) => e.stopPropagation()}><Icon name="right" size={16} /></button>
      {/if}
    </section>
  {/if}
</div>

<style>
  :global(*) { box-sizing: border-box; }
  :global(html, body) { width: 420px; height: 200px; margin: 0; overflow: hidden; background: transparent !important; color: var(--ib-color-on-surface); font-family: "Segoe UI Variable Text", "Segoe UI", Inter, system-ui, -apple-system, sans-serif; font-size: 13px; -webkit-font-smoothing: antialiased; }
  :global(body) { user-select: none; }
  button, input, select { font: inherit; }
  .island { position: relative; width: 420px; height: 200px; margin: 0 auto; display: flex; justify-content: center; align-items: flex-start; contain: layout paint; outline: none; }
  /* Cualquier control con teclado muestra el mismo anillo, con el color del tema. */
  button:focus-visible, input:focus-visible, select:focus-visible, .seek:focus-visible { outline: 2px solid var(--ib-color-primary); outline-offset: 2px; }

  /* Cápsula en reposo */
  .capsule { pointer-events: none; position: absolute; z-index: 2; top: 0; width: 180px; height: 36px; border-radius: 0 0 20px 20px; background: var(--ib-bg, var(--ib-color-surface-container-highest)); box-shadow: var(--ib-box-shadow, none); transition: transform var(--ib-spring-spatial-default-ms) var(--ib-spring-spatial-default), opacity var(--ib-spring-effects-default-ms) var(--ib-spring-effects-default); }
  .capsule .clock { display: block; font-style: normal; font-size: 13px; font-weight: 600; font-variant-numeric: tabular-nums; letter-spacing: .01em; line-height: 36px; text-align: center; color: var(--ib-color-on-surface); }
  .capsule span { display: block; width: 32px; height: 4px; margin: 8px auto; border-radius: 10px; background: var(--ib-color-primary); }
  .indicator { pointer-events: none; position: absolute; top: 8px; width: 36px; height: 8px; border-radius: 9px; background: var(--ib-color-primary); }

  /* Tarjeta desplegada: un reflejo suave arriba, como el cristal de una burbuja */
  .card { position: absolute; top: 0; left: 10px; width: 400px; height: 180px; display: flex; align-items: center; gap: 18px; padding: 52px 40px 16px; background-color: var(--ib-bg, var(--ib-color-surface-container)); background-image: var(--ib-sheen, linear-gradient(180deg, color-mix(in srgb, var(--ib-color-on-surface) 7%, transparent), transparent 46%)); text-shadow: var(--ib-text-shadow, none); border: var(--ib-border-width, 1px) solid var(--ib-border-color, var(--ib-color-outline-variant)); border-radius: 0 0 32px 32px; box-shadow: var(--ib-box-shadow, 0 16px 38px color-mix(in srgb, var(--ib-color-shadow) 30%, transparent)); animation: unfold var(--ib-spring-spatial-default-ms, 380ms) var(--ib-spring-spatial-default, cubic-bezier(.2, 1.2, .4, 1)) backwards; }
  /* Se despliega desde el tamaño de la cápsula (180×36) hasta la tarjeta; el recorte revela el contenido como una isla. */
  @keyframes unfold { from { clip-path: inset(0 calc(50% - 90px) calc(100% - 36px) calc(50% - 90px) round 0 0 20px 20px); opacity: 0; } 15% { opacity: 1; } to { clip-path: inset(0 0 0 0 round 0 0 32px 32px); opacity: 1; } }
  .expanded .capsule, .compact .capsule, .mini .capsule { opacity: 0; transform: translateY(-8px); }
  .body { flex: 1; min-width: 0; display: flex; align-items: center; gap: 16px; }
  .content { min-width: 0; flex: 1; display: flex; flex-direction: column; justify-content: center; }

  /* Cápsula compacta */
  .compact-content { position: relative; display: flex; align-items: center; gap: 10px; max-width: 300px; margin-top: 6px; padding: 8px 18px 8px 10px; border-radius: 0 0 22px 22px; background: var(--ib-bg, var(--ib-color-surface-container)); box-shadow: var(--ib-box-shadow, none); color: var(--ib-color-on-surface); font-size: 13px; font-weight: 600; letter-spacing: -.005em; }
  .compact-content > .compact-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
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

  /* Icono redondo (compacta) y grande (tarjetas de aviso) */
  .icon { width: 26px; height: 26px; flex: 0 0 auto; display: grid; place-items: center; color: var(--ib-color-on-primary-container); background: var(--ib-color-primary-container); border-radius: 50%; }
  .large { width: 64px; height: 64px; border-radius: 22px; }

  /* Escala tipográfica: 18 título, 13 apoyo, 12 etiquetas y controles, 11 cifras */
  h1 { margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 18px; font-weight: 650; line-height: 1.25; letter-spacing: -.02em; }
  .subtitle { margin: 3px 0 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ib-color-on-surface-variant); font-size: 13px; line-height: 1.3; }
  .source { margin: 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ib-color-primary); font-size: 12px; font-weight: 600; }
  .na { color: var(--ib-color-on-surface-variant); font-size: 12px; line-height: 1.4; }
  .na.ok { display: flex; align-items: center; gap: 6px; color: var(--ib-color-primary); }
  .progress { height: 6px; margin-top: 12px; overflow: hidden; border-radius: 6px; background: var(--ib-color-surface-container-highest); }
  .progress span { display: block; width: 100%; height: 100%; border-radius: 6px; transform-origin: left center; background: var(--ib-color-primary); }

  /* Multimedia: la carátula lleva un halo del color del tema; es lo único que brilla */
  .art { position: relative; width: 96px; height: 96px; align-self: center; flex: 0 0 auto; display: grid; place-items: center; overflow: hidden; border-radius: 24px; color: var(--ib-color-on-primary-container); background: var(--ib-color-primary-container); box-shadow: 0 10px 26px -6px color-mix(in srgb, var(--ib-color-primary) 55%, transparent), inset 0 0 0 1px color-mix(in srgb, var(--ib-color-on-surface) 10%, transparent); }
  .art img { width: 100%; height: 100%; object-fit: cover; transition: transform 420ms cubic-bezier(.2, .8, .2, 1), filter 300ms; }
  .art.paused img { transform: scale(.94); filter: saturate(.55) brightness(.85); }
  .art.paused { box-shadow: 0 6px 16px -8px color-mix(in srgb, var(--ib-color-primary) 30%, transparent), inset 0 0 0 1px color-mix(in srgb, var(--ib-color-on-surface) 10%, transparent); }
  .source { display: flex; align-items: center; gap: 7px; }
  .source-name { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  /* Ecualizador: solo se anima mientras suena; en pausa queda quieto y bajo */
  .eq { flex: none; display: inline-flex; align-items: flex-end; gap: 2px; width: 14px; height: 12px; }
  .eq i { flex: 1; height: 12px; border-radius: 2px; background: currentColor; transform-origin: bottom; transform: scaleY(.25); }
  .eq.on i { animation: eq 900ms ease-in-out infinite alternate; }
  .eq.on i:nth-child(2) { animation-duration: 700ms; animation-delay: -300ms; }
  .eq.on i:nth-child(3) { animation-duration: 1100ms; animation-delay: -600ms; }
  .eq.on i:nth-child(4) { animation-duration: 800ms; animation-delay: -150ms; }
  @keyframes eq { from { transform: scaleY(.25); } to { transform: scaleY(1); } }
  .media-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .vol-mini { display: flex; align-items: center; gap: 6px; flex: none; color: var(--ib-color-on-surface-variant); }
  .vol-mini input { width: 76px; }
  .timeline { display: flex; align-items: center; gap: 8px; margin-top: 6px; }
  .time { min-width: 32px; color: var(--ib-color-on-surface-variant); font-size: 11px; font-variant-numeric: tabular-nums; }
  .timeline .time:first-child { text-align: right; }
  .seek { flex: 1; height: 16px; display: flex; align-items: center; cursor: pointer; background: linear-gradient(color-mix(in srgb, var(--ib-color-on-surface) 18%, transparent), color-mix(in srgb, var(--ib-color-on-surface) 18%, transparent)) center / 100% 5px no-repeat; border-radius: 5px; overflow: hidden; }
  .seek span { display: block; width: 100%; height: 5px; border-radius: 5px; transform-origin: left center; background: var(--ib-color-primary); }
  .seek span { position: relative; transition: filter 120ms; }
  .seek:hover span { filter: brightness(1.15); }
  .seek { transition: background-size 120ms; }
  .seek:hover { background-size: 100% 7px; }
  .seek:hover span { height: 7px; }
  .transport { display: flex; align-items: center; justify-content: center; gap: 14px; }
  .transport button { width: 32px; height: 32px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 50%; background: transparent; color: var(--ib-color-on-surface); cursor: pointer; transition: background-color 120ms, transform 120ms; }
  .transport button:hover { background: color-mix(in srgb, var(--ib-color-on-surface) 12%, transparent); }
  .transport button:active { transform: scale(.92); }
  .transport .main { width: 38px; height: 38px; background: var(--ib-color-primary); color: var(--ib-color-on-primary); box-shadow: 0 6px 16px -4px color-mix(in srgb, var(--ib-color-primary) 70%, transparent); }
  .transport .main:hover { background: color-mix(in srgb, var(--ib-color-primary) 88%, var(--ib-color-on-primary)); }

  /* Deslizadores con el mismo trazo que la barra de posición */
  input[type="range"] { -webkit-appearance: none; appearance: none; height: 16px; margin: 0; background: transparent; cursor: pointer; --fill: var(--ib-color-primary); }
  input[type="range"]::-webkit-slider-runnable-track { height: 5px; border-radius: 5px; background: linear-gradient(to right, var(--fill) var(--p, 0%), color-mix(in srgb, var(--ib-color-on-surface) 18%, transparent) var(--p, 0%)); }
  input[type="range"]::-webkit-slider-thumb { -webkit-appearance: none; width: 14px; height: 14px; margin-top: -4.5px; border-radius: 50%; border: 0; background: var(--fill); box-shadow: 0 0 0 3px color-mix(in srgb, var(--ib-color-surface-container) 80%, transparent); transition: transform 120ms; }
  input[type="range"]:hover::-webkit-slider-thumb { transform: scale(1.15); }
  .sliders { gap: 12px; }
  .slider-row { display: flex; align-items: center; gap: 12px; }
  .slider-row input { flex: 1; min-width: 0; }
  .slider-icon { width: 20px; display: grid; place-items: center; color: var(--ib-color-on-surface-variant); }
  .pct { min-width: 30px; text-align: right; color: var(--ib-color-on-surface-variant); font-size: 11px; font-variant-numeric: tabular-nums; }
  .app-name { width: 64px; flex: none; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; color: var(--ib-color-on-surface-variant); }
  .app-name.wide { width: auto; flex: 1; }

  /* Hora y calendario */
  .content.clock-row { flex-direction: row; align-items: center; gap: 16px; }
  .clock-text { flex: 1; min-width: 0; }
  .clock-text h1 { font-size: 34px; font-weight: 600; line-height: 1.05; letter-spacing: -.035em; font-variant-numeric: tabular-nums; }
  .cal { display: grid; grid-template-columns: repeat(7, 20px); grid-auto-rows: 15px; font-size: 10px; line-height: 15px; text-align: center; font-variant-numeric: tabular-nums; }
  .cal .head { color: var(--ib-color-on-surface-variant); }
  .cal .today { border-radius: 50%; background: var(--ib-color-primary); color: var(--ib-color-on-primary); font-weight: 700; }

  /* Herramientas y ajustes: todas las tarjetas miden lo mismo; lo que no cabe se desplaza */
  .tool, .sliders { justify-content: flex-start; max-height: 112px; overflow-y: auto; padding-right: 6px; scrollbar-width: thin; scrollbar-color: var(--ib-color-primary) transparent; }
  .tool { gap: 6px; }
  .tool-row { display: flex; gap: 6px; align-items: center; }
  .search { width: 100%; padding: 7px 12px; border-radius: 12px; border: 1px solid var(--ib-color-outline-variant); background: color-mix(in srgb, var(--ib-color-surface-container-highest) 55%, transparent); color: inherit; font-size: 13px; transition: border-color 120ms; }
  .search::placeholder { color: var(--ib-color-on-surface-variant); opacity: .8; }
  .search:focus { border-color: var(--ib-color-primary); outline: none; }
  .tool-main { flex: 1; min-width: 0; text-align: left; padding: 6px 12px; border-radius: 12px; border: 0; background: color-mix(in srgb, var(--ib-color-primary) 16%, transparent); color: inherit; font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; transition: background-color 120ms, transform 120ms; }
  .tool-main:hover { background: color-mix(in srgb, var(--ib-color-primary) 26%, transparent); }
  .tool-main:active { transform: scale(.98); }
  .tool-main:disabled { opacity: .45; cursor: default; }
  .tool-main.on { background: var(--ib-color-primary); color: var(--ib-color-on-primary); }
  .tool-main.step { flex: 1; display: grid; place-items: center; padding: 6px 0; }
  .tool-main.chip { text-align: center; }
  select.tool-main { appearance: none; padding-right: 12px; }
  .segmented { gap: 2px; padding: 3px; border-radius: 14px; background: color-mix(in srgb, var(--ib-color-surface-container-highest) 70%, transparent); }
  .segmented .seg { text-align: center; padding: 4px 6px; font-size: 12px; background: transparent; }
  .segmented .seg:hover { background: color-mix(in srgb, var(--ib-color-primary) 16%, transparent); }
  .segmented .seg.on { background: var(--ib-color-primary); }
  .tool-x, .tool-add { display: inline-flex; align-items: center; justify-content: center; gap: 6px; border: 0; border-radius: 10px; background: transparent; color: var(--ib-color-on-surface-variant); font-size: 12px; cursor: pointer; padding: 6px 8px; transition: background-color 120ms, color 120ms; }
  .tool-x:hover, .tool-add:hover { background: color-mix(in srgb, var(--ib-color-on-surface) 10%, transparent); color: var(--ib-color-on-surface); }
  .tool-x.on { color: var(--ib-color-primary); }
  .card-actions { margin-top: 10px; flex-wrap: wrap; }
  .switch { position: relative; flex: none; width: 38px; height: 22px; padding: 0; border: 0; border-radius: 11px; background: var(--ib-color-surface-container-highest); cursor: pointer; transition: background-color 140ms; }
  .switch::after { content: ""; position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: 50%; background: var(--ib-color-on-surface-variant); transition: transform var(--ib-spring-spatial-default-ms, 200ms) var(--ib-spring-spatial-default, ease), background-color 140ms; }
  .switch[aria-checked="true"] { background: var(--ib-color-primary); }
  .switch[aria-checked="true"]::after { transform: translateX(16px); background: var(--ib-color-on-primary); }
  .swatches { display: flex; align-items: center; gap: 8px; padding: 2px 0; }
  .swatch { flex: none; width: 28px; height: 28px; padding: 0; border: 0; border-radius: 50%; background: var(--swatch); cursor: pointer; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ib-color-on-surface) 18%, transparent); transition: transform 120ms; }
  .swatch.system { background: conic-gradient(var(--ib-color-primary) 0 50%, var(--ib-color-surface-container-highest) 0); }
  .swatch:hover { transform: scale(1.1); }
  .swatch[aria-checked="true"] { box-shadow: 0 0 0 2px var(--ib-color-surface-container), 0 0 0 4px var(--ib-color-on-surface); }
  input[type="color"]::-webkit-color-swatch-wrapper { padding: 0; }
  input[type="color"]::-webkit-color-swatch { border: 0; border-radius: 50%; }
  input[type="color"] { width: 28px; height: 28px; padding: 0; border: 0; border-radius: 50%; background: none; cursor: pointer; }

  /* Pestañas de fuentes y flechas */
  .tabs { position: absolute; top: 6px; left: 50%; max-width: 392px; transform: translateX(-50%); display: flex; align-items: stretch; gap: 3px; padding: 3px; border-radius: 22px; background: var(--ib-color-surface-container-highest); }
  .tab { flex: 1 1 auto; min-width: 44px; max-width: 120px; height: 30px; display: flex; align-items: center; justify-content: center; gap: 6px; padding: 0 12px; border: 0; border-radius: 19px; background: transparent; color: var(--ib-color-on-surface-variant); font-size: 12px; font-weight: 500; cursor: pointer; transition: background-color 120ms, color 120ms; }
  .tab:hover { color: var(--ib-color-on-surface); background: color-mix(in srgb, var(--ib-color-primary) 14%, transparent); }
  .tab.on { background: var(--ib-color-primary); color: var(--ib-color-on-primary); }
  .tab > span { pointer-events: none; }
  .tab-icon { display: inline-grid; place-items: center; }
  .tab-label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .arrow { position: absolute; top: 96px; width: 28px; height: 52px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 14px; background: color-mix(in srgb, var(--ib-color-surface-container-highest) 80%, transparent); color: var(--ib-color-on-surface); cursor: pointer; transition: background-color 120ms; }
  .arrow.prev { left: 6px; } .arrow.next { right: 6px; }
  .arrow:hover { background: color-mix(in srgb, var(--ib-color-primary) 24%, transparent); }

  /* Paneles de ajustes: pasos, atajos, navegación, desplegables y desvanecido al desplazar */
  .tool-main.mini { flex: none; width: 32px; padding: 6px 0; text-align: center; font-weight: 600; }
  .tool-main.nav { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .tool-main.nav::after { content: "›"; flex: none; font-size: 17px; line-height: 1; color: var(--ib-color-on-surface-variant); transition: transform 140ms; }
  .tool-main.nav:hover::after { transform: translateX(3px); color: var(--ib-color-on-surface); }
  .tool-main.keys { display: flex; align-items: center; gap: 4px; }
  kbd { padding: 1px 6px; border-radius: 6px; background: color-mix(in srgb, var(--ib-color-on-surface) 12%, transparent); box-shadow: inset 0 -1px 0 color-mix(in srgb, var(--ib-color-on-surface) 22%, transparent); font: 600 11px/1.5 inherit; font-family: inherit; text-transform: capitalize; }
  .hint { color: var(--ib-color-primary); font-size: 12px; }
  select.tool-main { padding-right: 28px; background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='6' fill='none' stroke='%23999' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M1 1l4 4 4-4'/%3E%3C/svg%3E"); background-repeat: no-repeat; background-position: right 11px center; }
  select.tool-main option { background: var(--ib-color-surface-container-highest); color: var(--ib-color-on-surface); }
  .segmented .seg.on { box-shadow: 0 2px 8px -2px color-mix(in srgb, var(--ib-color-primary) 60%, transparent); }
  .tool-row:not(.segmented) > .app-name:first-child { width: 78px; }
  .tool-row .na { margin-left: auto; font-variant-numeric: tabular-nums; }
  .tool, .sliders { -webkit-mask-image: linear-gradient(to bottom, #000 calc(100% - 10px), transparent); mask-image: linear-gradient(to bottom, #000 calc(100% - 10px), transparent); padding-bottom: 8px; }
  details > summary { cursor: pointer; padding: 2px 0; }
  details[open] > summary { margin-bottom: 6px; }
  details input { margin-bottom: 6px; }
  input[type="color"]:hover, .swatch:focus-visible { transform: scale(1.1); }

  /* Entrada escalonada del contenido de la tarjeta */
  .body > * { animation: rise 340ms cubic-bezier(.2, .8, .2, 1) backwards; }
  .body > :nth-child(2) { animation-delay: 50ms; }
  @keyframes rise { from { opacity: 0; transform: translateY(6px); } to { opacity: 1; transform: none; } }
  .tool-main:focus-visible, .tab:focus-visible { outline-offset: 1px; }
  @media (prefers-reduced-motion: reduce) { *, *::before, *::after { transition-duration: 0.01ms !important; } .card, .body > * { animation: none; } .eq.on i { animation: none; transform: scaleY(.66); } }
</style>
