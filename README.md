# Lupa de muestreo

En Windows x64, ejecute `build_run.bat` para compilar y abrir la aplicación o `release.bat` para generar `target\release\lupa.exe`.

El icono de la aplicación se deriva de `assets/icon5.png` en tiempo de compilación (`build.rs`) y queda embebido en el `.exe` y en las ventanas. El PNG es la única fuente de imagen.

1. Con la ventana de Lupa activa, sitúe el puntero en el monitor deseado y pulse **Ctrl+Q**.
2. Arrastre para dibujar un rectángulo de al menos 8 × 8 píxeles. Puede ajustar los bordes o las esquinas.
3. Pulse **Ctrl+W** para ampliar el área seleccionada a pantalla completa.
4. Durante el zoom, **Ctrl+Q** permite reajustar la selección. **Esc** cancela la selección o termina el zoom. **F3** también termina el zoom.

Los controles de teclado son locales a las ventanas de Lupa. El contenido protegido puede aparecer negro.

## Apariencias

La interfaz incluye tres temas conmutables en caliente:

| Tema | Carácter | Atajo visual |
|------|----------|--------------|
| **Signal Frame** | Técnico, cian sobre carbón, retícula de captura | `Tema · SIGNAL` |
| **Glass HUD** | Cristal esmerilado, violeta, bordes redondeados | `Tema · GLASS` |
| **Precision Lab** | Instrumento de medición, ámbar sobre azul, reglas milimétricas | `Tema · PRECISION` |

Pulse **T** o el botón **Tema** del panel para pasar al siguiente. El tema y el ajuste de contraste se guardan en `lupa.cfg`, junto al ejecutable, y se restauran al volver a abrir Lupa.

El panel de control se puede arrastrar desde la cabecera y muestra el modo actual (reposo / seleccionando / ampliando).

## Verificación

Ejecute `cargo test` para comprobar las transiciones y las coordenadas. En el escritorio, pruebe la selección y el zoom con escalado del 125 % y del 150 %, compruebe que la imagen en movimiento se amplía sin reflejar la salida y verifique que las combinaciones conservan su comportamiento habitual cuando otra aplicación tiene el foco.

El panel **Control de Lupa** permanece visible durante la selección y el zoom. Pulse **Cerrar** o la **X** del panel para terminar la aplicación.

Durante el zoom, pulse **C** para alternar entre el contraste realzado y los colores originales. El realce se activa al abrir Lupa y conserva su ajuste durante la sesión.
