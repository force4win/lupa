# Misiones de implementación: Lupa de Muestreo en Rust (Windows)

## Objetivo
Construir una aplicación de escritorio en Rust para Windows (10 2004+ / 11) que permita activar un **modo muestreo** mediante voz (`"activar modo muestreo"`), delimitar un rectángulo sobre el escritorio o una ventana, fijarlo con **`F2`** para retransmitirlo escalado a pantalla completa como lupa (evitando el efecto espejo infinito), y salir de la retransmisión con **`F3`**.

## Reglas generales para la IA generadora
- Mantener el renderizado y la captura desacoplados del hilo de reconocimiento de voz (comunicación por canales `mpsc` o cola lock-free).
- Trabajar siempre en coordenadas físicas de píxeles considerando el DPI scaling de Windows.
- Evitar bucles de retroalimentación visual aplicando exclusión de captura en la ventana de salida.
- Proveer atajos globales del sistema para que funcionen aunque otra aplicación tenga el foco.
- Incluir manejo explícito de errores y limpieza de recursos/hotkeys al cerrar.

## Máquina de estados requerida
- **`Idle` (Reposo):** espera el comando de voz `"activar modo muestreo"` (o un disparador de respaldo configurable).
- **`Sampling` (Ajuste de rectángulo):** muestra un overlay transparente *topmost* para arrastrar y redimensionar el rectángulo. Al pulsar **`F2`**, guarda `(x, y, width, height)` en píxeles físicos y pasa a `Magnifying`.
- **`Magnifying` (Retransmisión a pantalla completa):** oculta el marco de selección, aplica exclusión de captura a la ventana de salida y retransmite el recorte escalado a pantalla completa.
  - **`F2`** en este estado: permite reajustar/volver a `Sampling` (opcionalmente conservando el último rectángulo como base).
  - **`F3`** en este estado: detiene la retransmisión, restaura la visibilidad/estado normal y regresa a `Idle`.

## Misiones

### Misión 1: Estructura del proyecto y configuración Win32
- **Entregable:** `Cargo.toml` y módulo base de interoperabilidad con Windows.
- **Requisitos:**
  - Configurar dependencias para captura de pantalla (`windows-capture` o equivalente WGC/DXGI) y APIs de Win32 (`windows` crate).
  - Declarar DPI awareness por monitor para evitar desfasajes de coordenadas.
  - Implementar funciones auxiliares para:
    - Excluir la ventana de retransmisión de capturas mediante `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)`.
    - Registrar hotkeys globales con `RegisterHotKey`: `F2` (`HOTKEY_F2_ID`) y `F3` (`HOTKEY_F3_ID`).
    - Desregistrar ambos hotkeys al salir.

### Misión 2: Máquina de estados y bus de eventos
- **Entregable:** módulo de control de estados (`Idle`, `Sampling`, `Magnifying`) y comandos (`VoiceActivateSampling`, `HotkeyF2`, `HotkeyF3`, `Cancel`).
- **Requisitos:**
  - Validar transiciones permitidas (en especial que `F3` saque de `Magnifying` hacia `Idle` y limpie el bucle de retransmisión).
  - Almacenar el rectángulo seleccionado (`RectPx { x, y, width, height }`) con validación de ancho/alto mínimos.

### Misión 3: Overlay interactivo de selección (`Sampling`)
- **Entregable:** ventana transparente *topmost* de pantalla completa para trazar y ajustar el rectángulo.
- **Requisitos:**
  - Permitir arrastrar para crear el rectángulo y ajustar bordes/esquinas si es necesario.
  - Dibujar borde semitransparente y dimensiones en píxeles.
  - Mapear coordenadas del puntero a píxeles físicos del monitor activo.
  - Confirmar el área con el hotkey global `F2`.

### Misión 4: Captura recortada y retransmisión a pantalla completa (`Magnifying`)
- **Entregable:** pipeline de captura del rectángulo y ventana de salida escalada.
- **Requisitos:**
  - Aplicar `WDA_EXCLUDEFROMCAPTURE` antes de mostrar la retransmisión para prevenir el efecto espejo.
  - Capturar únicamente la región delimitada (o recortar lo antes posible para reducir latencia).
  - Escalar el fragmento a pantalla completa manteniendo fluidez.
  - Manejar el caso de ventanas protegidas/DRM (mostrar aviso o fallback sin colgar el hilo).
  - Al recibir `F3`, detener el stream de captura, ocultar/cerrar la ventana de retransmisión y volver a `Idle`.

### Misión 5: Disparador de voz en español (`"activar modo muestreo"`)
- **Entregable:** worker de audio/voz en hilo separado que emita `VoiceActivateSampling`.
- **Requisitos:**
  - Normalizar texto (minúsculas, sin acentos extra) y aplicar umbral de confianza o confirmación mínima para reducir falsos positivos.
  - No bloquear el hilo de UI ni el bucle de captura.
  - Incluir un comando/botón o atajo de prueba en modo desarrollo para simular el comando de voz sin micrófono.

### Misión 6: Pruebas de aceptación y verificación
- **Entregable:** checklist de pruebas y documentación breve de ejecución.
- **Casos obligatorios:**
  1. Decir `"activar modo muestreo"` desde `Idle` abre el overlay de selección.
  2. Arrastrar un área sobre una ventana o el escritorio y pulsar `F2` inicia la lupa a pantalla completa sin efecto espejo.
  3. Pulsar `F3` durante `Magnifying` detiene la retransmisión y devuelve la app a `Idle`.
  4. Probar con escalado DPI (por ejemplo, 125% o 150%) y verificar que el recorte coincide con lo seleccionado.
  5. Cerrar la aplicación y confirmar que `F2` y `F3` quedan liberados en el sistema.