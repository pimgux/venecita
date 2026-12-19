# Venecita Dock — ventana de ajustes (Español)
# Cada id de mensaje aquí debe existir también en en/settings.ftl (lo verifica un test).

window-title = Ajustes de Venecita Dock

# Acciones compartidas
save = Guardar
cancel = Cancelar
close = Cerrar
add = Añadir
remove = Quitar
delete = Eliminar
rename = Renombrar
duplicate = Duplicar
edit = Editar

unsaved-changes = Tenés cambios sin guardar.
save-failed = No se pudo guardar: { $error }

# Pestañas
tab-layout = Distribución
tab-displays = Pantallas
tab-profiles = Perfiles
tab-hotkeys = Atajos
tab-general = General

# --- Editor de distribución ---
layout-editor-title = Editor de distribución
select-profile = Perfil
select-layout = Distribución
dynamic-zone = Zona dinámica
mark-dynamic = Marcar la selección como zona dinámica
clear-dynamic = Quitar la zona dinámica
zone-apps = Aplicaciones en esta zona
running-apps = Aplicaciones abiertas
type-app = Escribí un id o nombre de app
drag-hint = Arrastrá sobre celdas vacías para elegir una zona (⌥/Alt + arrastrar: también sobre otras zonas). Arrastrá una regla para moverla (también a otra pantalla), o sus bordes para cambiarle el tamaño. Hacé clic de nuevo para llegar a una zona de abajo. Arrastrá una pantalla por su barra para ubicarla como está en tu escritorio; el botón «Principal» la marca como principal.
primary-display = Principal
reset-arrangement = Usar la disposición del sistema
reset-arrangement-hint = Olvida dónde ubicaste las pantallas de esta distribución y las dibuja como las tiene el sistema.
primary-display-on = Pantalla principal: el modo foco trae la ventana acá. Clic para desmarcarla.
primary-display-off = Marcarla como principal: el modo foco va a traer la ventana acá.
draw-new-zone = Dibujar zona nueva
draw-new-zone-active = Dibujando… (Esc para cancelar)
draw-new-zone-hint = El próximo arrastre dibuja una zona nueva aunque haya otras debajo (las zonas se pueden superponer). Es lo mismo que ⌥/Alt + arrastrar.
no-selection = Seleccioná una zona en una pantalla para añadir o editar una regla.
rule-count = { $count } regla(s)
new-rule = Nueva regla
apply-rule = Aplicar

# --- Pantallas ---
displays-title = Pantallas
connected-displays = Pantallas conectadas
defined-displays = Definidas en tu configuración
identify = Identificar
identify-hint = Muestra un número por un momento en cada pantalla.
assign-as = Asignar como…
merge-into = Unificar con…
merge-into-hint = Pasa las distribuciones y reglas que usan esta pantalla a la que elijas, y borra esta definición.
display-name = Nombre
display-resolution = Resolución
display-builtin = Integrada
display-external = Externa
display-grid = Grilla

# --- Perfiles ---
profiles-title = Perfiles
new-profile = Nuevo perfil
profile-name = Nombre del perfil
layouts = Distribuciones
new-layout = Nueva distribución
layout-name = Nombre de la distribución
layout-displays = Pantallas usadas
no-profiles = Todavía no hay perfiles. Creá uno para empezar.

# --- Atajos ---
hotkeys-title = Atajos de teclado
col-action = Acción
col-shortcut = Atajo
press-keys = Presioná las teclas…
conflict-warning = Este atajo ya lo usa otra acción.
reset-hotkeys = Restaurar los predeterminados

# --- General ---
general-title = General
general-language = Idioma
lang-auto = Automático (según el sistema)
lang-en = English
lang-es = Español
general-grid = Grilla predeterminada
grid-cols = Columnas
grid-rows = Filas
general-gap = Espacio entre ventanas
general-launch-at-login = Iniciar con el sistema
general-ignore = Aplicaciones ignoradas
ignore-hint = Estas aplicaciones nunca se mueven.

focus-title = Modo foco
focus-size = Tamaño de la ventana enfocada
focus-dim = Opacidad del oscurecido

dim-title = Oscurecer las demás ventanas
dim-enabled = Oscurecer todas las ventanas salvo la enfocada
dim-opacity = Intensidad

api-title = API local
api-enabled = Activar la API local
api-bind = Dirección de escucha
api-allow-lan = Permitir conexiones desde la red local
api-lan-warning = ⚠ Exponer la API a la red permite que otros dispositivos controlen tus ventanas. Mantené el token en secreto.
api-token = Token de acceso
token-show = Mostrar
token-hide = Ocultar
token-copy = Copiar
token-rotate = Rotar
token-rotated = Se generó un token nuevo.

# --- Marco de la ventana ---
saved = Guardado.
discard = Descartar
problems = { $count } problema(s) para corregir
load-failed = No se pudo leer el archivo de configuración
open-file = Abrir el archivo en un editor de texto
no-layouts = Este perfil todavía no tiene distribuciones. Añadí una en la pestaña Perfiles.
displays-matched-as = Definida como
display-unmatched = sin definir
capture-hint = Hacé clic en un atajo y presioná las teclas nuevas (Esc cancela). Si el sistema o el propio Venecita capturan las teclas, escribí el atajo.
token-missing = Todavía no hay token.

# --- Acciones (atajos) ---
dir-left = a la izquierda
dir-right = a la derecha
dir-up = arriba
dir-down = abajo
edge-left = borde izquierdo
edge-right = borde derecho
edge-up = borde superior
edge-down = borde inferior
target-next = siguiente
target-prev = anterior

action-move_zone = Mover { $dir }
action-move_zone-desc = Mueve la ventana enfocada una celda { $dir }, sin cambiar su tamaño.
action-grow = Agrandar ({ $edge })
action-grow-desc = Empuja el { $edge } de la ventana una celda hacia afuera.
action-shrink = Achicar ({ $edge })
action-shrink-desc = Mete el { $edge } de la ventana una celda hacia adentro.
action-move_to_display = Mover a la pantalla { $target }
action-move_to_display-desc = Envía la ventana enfocada a la pantalla { $target }, manteniendo su zona.
action-snap_to_grid = Ajustar a la grilla
action-snap_to_grid-desc = Lleva la ventana a la zona más cercana, sin recordarla.
action-pin_here = Fijar aquí
action-pin_here-desc = Ajusta la ventana y recuerda esa zona para su aplicación.
action-stack_next = Siguiente ventana de la zona
action-stack_next-desc = Muestra la siguiente ventana que comparte la zona de la ventana enfocada.
action-stack_prev = Ventana anterior de la zona
action-stack_prev-desc = Muestra la ventana anterior que comparte la zona de la ventana enfocada.
action-dynamic_next = Siguiente en la zona dinámica
action-dynamic_next-desc = Muestra la siguiente ventana de la zona dinámica.
action-dynamic_prev = Anterior en la zona dinámica
action-dynamic_prev-desc = Muestra la ventana anterior de la zona dinámica.
action-focus_window = Enfocar una ventana
action-focus_window-desc = Trae al frente una ventana en particular.
action-focus_mode_toggle = Modo foco
action-focus_mode_toggle-desc = Agranda la ventana enfocada y oscurece el resto. Otra vez para salir.
action-relayout_all = Ordenar ventanas
action-relayout_all-desc = Vuelve a poner cada ventana en su lugar.
action-activate_profile = Perfil «{ $name }»
action-activate_profile-desc = Cambia a este perfil (se desactiva la elección automática).
action-next_profile = Siguiente perfil
action-next_profile-desc = Pasa al siguiente perfil que sirve para las pantallas conectadas.
action-auto_profile = Perfil automático
action-auto_profile-desc = Vuelve a elegir el perfil según las pantallas conectadas.
action-activate_layout = Distribución «{ $name }»
action-activate_layout-desc = Cambia a esta distribución del perfil activo mientras sus pantallas estén conectadas (se desactiva la elección automática).
action-next_layout = Siguiente distribución
action-next_layout-desc = Pasa a la siguiente distribución del perfil activo que sirve para las pantallas conectadas.
action-auto_layout = Distribución automática
action-auto_layout-desc = Vuelve a elegir la distribución según las pantallas conectadas.
action-toggle_pause = Pausar / reanudar
action-toggle_pause-desc = Detiene o reanuda el acomodado de ventanas.
action-open_settings = Abrir ajustes
action-open_settings-desc = Abre esta ventana.

# --- Rediseño ---
general-grid-desc = Filas × columnas en que se divide cada pantalla, salvo que tenga su propia grilla.
general-behavior = Comportamiento
general-auto-arrange = Ordenar automáticamente
general-auto-arrange-desc = Vuelve a poner una ventana en su zona apenas la movés y la soltás.
files-title = Archivos
open-config = Abrir archivo de configuración
open-logs = Ver registros
zone-title = Zona seleccionada
zone-actions = Acciones
add-app = Añadir app
rules-title = Reglas de esta distribución
connected-hint = Tocá «Asignar como…» para usar una pantalla en tus distribuciones.
profile-actions = Este perfil
creating-rule = Regla nueva: elegí sus apps y tocá Aplicar.
editing-rule = Editando la regla de { $apps }. Dibujá sobre celdas libres para una nueva.
layout-in-use = En uso ahora
layout-not-in-use = Las reglas solo se aplican en la distribución en uso, y con las pantallas conectadas ahora no es esta. En uso: { $layout }.
go-to-in-use = Ir a la que está en uso
no-layout-fits = Ninguna distribución sirve para las pantallas conectadas: revisá las pestañas Pantallas y Perfiles.
layout-missing-displays = Esta distribución necesita pantallas que no están conectadas, o que otra definición ya tomó: { $displays }.
display-not-in-layout = { $display } está conectada pero esta distribución no la usa: sus ventanas solo van a la zona dinámica.
add-to-layout = Agregar a esta distribución
setup-pending = Venecita Dock no va a mover ninguna ventana hasta que crees tu primera zona: arrastrá sobre una pantalla, elegí sus apps y guardá.
display-added-to-layout = Pantalla `{ $display }` agregada a esta distribución.
rule-app-open = Esta app está abierta ahora
new-shortcut = Nuevo atajo
new-shortcut-direction = Dirección
new-shortcut-display = Pantalla
new-shortcut-choose-keys = Elegir las teclas…
new-shortcut-added = Atajo añadido. Guardá para usarlo.
new-shortcut-invalid = no es un atajo válido (necesita ctrl, alt, shift o cmd, o una tecla de función)
pick-move_zone = Mover a la zona vecina…
pick-grow = Agrandar…
pick-shrink = Achicar…
pick-move_to_display = Mover a otra pantalla…
pick-activate_profile = Cambiar a un perfil…
pick-activate_layout = Cambiar a una distribución…
copy-to = Copiar a…
layout-copied = Distribución copiada a { $profile }.
copy-rules-to = Copiar reglas a…
rules-copied = Reglas copiadas a «{ $layout }»: { $added } nuevas, { $updated } actualizadas.
rules-skipped = { $skipped } quedaron afuera: están en una pantalla que «{ $layout }» no usa.
dynamic-zone-copied = También se copió la zona dinámica.

# --- Actualizaciones (General) ---
update-title = Actualizaciones
update-current = Versión actual
update-latest = Última versión
update-checking = Buscando actualizaciones…
update-check = Buscar actualizaciones
update-up-to-date = Estás usando la última versión.
update-available = Está disponible la versión { $version }.
update-check-failed = No se pudo buscar actualizaciones.
update-install = Actualizar a { $version }
update-notes = Novedades
update-open-page = Descargar de GitHub
update-no-package = Esa versión no tiene un paquete para este sistema: descargala desde su página de GitHub.
update-save-first = Guardá o descartá los cambios antes de actualizar.
update-downloading = Descargando… { $done } de { $total }
update-downloading-unknown = Descargando… { $done }
update-launched = Instalando… Venecita Dock se va a cerrar y volver a abrir sola.
update-dmg-opened = Se abrió la imagen de disco: salí de Venecita Dock desde la barra de menú, arrastrá la app a Aplicaciones (reemplazando la anterior) y volvé a abrirla.
update-error-network = No hay conexión con GitHub; revisá la conexión a internet ({ $detail }).
update-error-rate-limited = GitHub está limitando las consultas por un rato. Probá de nuevo en unos minutos.
update-error-http = GitHub respondió con un error (HTTP { $code }).
update-error-response = La respuesta de GitHub no es la esperada.
update-error-url = Se rechazó una dirección de descarga que no es de GitHub.
update-error-hash = La descarga no coincide con su suma SHA-256: se borró y no se instaló nada. Probá de nuevo.
update-error-too-large = La descarga es mucho más grande de lo esperado; se canceló.
update-error-file = No se pudo guardar la descarga: { $detail }
update-error-launch = No se pudo abrir el instalador: { $detail }
