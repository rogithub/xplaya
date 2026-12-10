// "Mostrar en el kiosko" en la PC de la papelería (templates/app/kiosko_mostrar.html,
// routes/kiosko_mostrar.rs). pdf.js abre el PDF aquí y pinta la página elegida en un canvas del
// tamaño de la Elo; ese canvas, en JPEG, es lo único que se sube. pdf.js se carga desde el CDN
// la primera vez que se elige un PDF (build "legacy": funciona en navegadores no tan nuevos).
const PDFJS = 'https://cdn.jsdelivr.net/npm/pdfjs-dist@4.10.38/legacy/build/';

// La Elo es de 1920×1080; un poco más, para que el texto chico se lea nítido.
const ANCHO = 2400;
const ALTO = 1350;

// Lo que no imprime ninguna de las impresoras de la tienda: la prueba de márgenes del
// 2026-12-10 dio 3 a 5 mm según la orilla y la impresora (R1, R2, K1, K2); 5 mm cubre a todas.
const ORILLA_MM = 5;
// Alto de la tira con la leyenda, en proporción al ancho de la hoja.
const TIRA = 0.08;

// La franja de `ORILLA_MM` en las cuatro orillas de la hoja (ancho × alto en px, a `escala` px
// por punto PDF), rayada en rojo con su borde punteado, y la leyenda en la tira de abajo.
function marcarOrilla(ctx, ancho, alto, escala, tira, hoja) {
    const b = ORILLA_MM * (72 / 25.4) * escala;   // mm → puntos PDF → px
    ctx.save();
    // Solo el marco: el rectángulo de afuera menos el de adentro (regla evenodd).
    const marco = new Path2D();
    marco.rect(0, 0, ancho, alto);
    marco.rect(b, b, ancho - 2 * b, alto - 2 * b);
    ctx.fillStyle = 'rgba(220, 38, 38, 0.30)';
    ctx.fill(marco, 'evenodd');
    ctx.clip(marco, 'evenodd');
    ctx.strokeStyle = 'rgba(185, 28, 28, 0.75)';
    ctx.lineWidth = Math.max(2, b / 6);
    const paso = Math.max(8, b / 2);
    for (let x = -alto; x < ancho; x += paso) {
        ctx.beginPath();
        ctx.moveTo(x, alto);
        ctx.lineTo(x + alto, 0);
        ctx.stroke();
    }
    ctx.restore();
    ctx.save();
    ctx.setLineDash([b / 2, b / 3]);
    ctx.strokeStyle = '#b91c1c';
    ctx.lineWidth = Math.max(2, b / 8);
    ctx.strokeRect(b, b, ancho - 2 * b, alto - 2 * b);
    ctx.restore();

    ctx.fillStyle = '#1f1f1f';
    ctx.fillRect(0, alto, ancho, tira);
    ctx.fillStyle = '#fff';
    ctx.font = `600 ${Math.round(tira * 0.36)}px system-ui, sans-serif`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(`${hoja} · La orilla rayada (5 mm) no sale al imprimir`, ancho / 2, alto + tira / 2, ancho * 0.94);
}

// Las hojas en que imprime la tienda, en mm (ancho × alto, derecha).
const HOJAS = [
    ['Carta', 216, 279],
    ['Oficio', 216, 340],
    ['Tabloide', 279, 432],
    ['A4', 210, 297],
];

// Nombre y medidas de una página de `ancho` × `alto` puntos PDF. `conocida`: es una de las
// HOJAS (derecha o acostada), con 2 mm de tolerancia por el redondeo de cada programa.
function tamanoHoja(ancho, alto) {
    const mm = (pt) => Math.round((pt * 25.4) / 72);
    const [w, h] = [mm(ancho), mm(alto)];
    const [chico, grande] = w < h ? [w, h] : [h, w];
    const hoja = HOJAS.find(([, a, b]) => Math.abs(chico - a) <= 2 && Math.abs(grande - b) <= 2);
    const medidas = `${w} × ${h} mm`;
    return hoja
        ? { texto: `${hoja[0]} · ${medidas}`, nombre: hoja[0], conocida: true }
        : { texto: medidas, nombre: medidas, conocida: false };
}

let pdfjs = null;
async function cargarPdfjs() {
    if (!pdfjs) {
        pdfjs = await import(PDFJS + 'pdf.min.mjs');
        pdfjs.GlobalWorkerOptions.workerSrc = PDFJS + 'pdf.worker.min.mjs';
    }
    return pdfjs;
}

document.addEventListener('alpine:init', () => {
    Alpine.data('kioskoMostrarPc', (maxMb) => {
    // Fuera del estado de Alpine: sus proxies rompen los objetos de pdf.js (campos privados).
    let pdf = null;
    let tarea = null;
    return {
        nombre: '',
        paginas: 0,
        pagina: 1,
        giro: 0,            // 0, 90 o 270: cuánto se gira la hoja en la pantalla
        orilla: true,       // marcar los 5 mm que las impresoras no imprimen
        tamano: null,       // de la página que se ve: tamanoHoja()
        encima: false,      // arrastrando un archivo sobre la página
        pintando: false,
        enviando: false,
        error: '',
        aviso: '',

        elegir(e) {
            const archivo = e.target.files[0];
            e.target.value = '';
            if (archivo) this.abrir(archivo);
        },
        soltar(e) {
            this.encima = false;
            const archivo = e.dataTransfer.files[0];
            if (archivo) this.abrir(archivo);
        },

        async abrir(archivo) {
            this.error = '';
            this.aviso = '';
            if (archivo.type !== 'application/pdf' && !/\.pdf$/i.test(archivo.name)) {
                this.error = 'Eso no es un PDF.';
                return;
            }
            try {
                const lib = await cargarPdfjs();
                const datos = new Uint8Array(await archivo.arrayBuffer());
                const nuevo = await lib.getDocument({ data: datos }).promise;
                if (pdf) pdf.destroy();
                pdf = nuevo;
                this.nombre = archivo.name;
                this.paginas = pdf.numPages;
                this.pagina = 1;
                await this.pintar();
            } catch (err) {
                console.error(err);
                this.error = 'No se pudo abrir el PDF. ¿Tiene contraseña o está dañado?';
            }
        },

        irPagina(n) {
            if (!this.paginas || !Number.isFinite(n)) return;
            this.pagina = Math.min(Math.max(1, Math.round(n)), this.paginas);
            this.pintar();
        },
        girar(g) {
            this.giro = g;
            this.pintar();
        },
        cambiarOrilla() {
            this.orilla = !this.orilla;
            this.pintar();
        },

        // La página, ya girada, lo más grande que quepa en ANCHO×ALTO. Con `orilla`, encima la
        // franja que las impresoras no imprimen y, abajo de la hoja, una tira con la leyenda.
        // Todo se arma derecho en `hoja` y al final se gira completo al canvas que se manda, para
        // que la leyenda quede del mismo lado que la hoja.
        async pintar() {
            if (!pdf) return;
            this.aviso = '';
            this.pintando = true;
            if (tarea) tarea.cancel();
            try {
                const pag = await pdf.getPage(this.pagina);
                const base = pag.getViewport({ scale: 1, rotation: pag.rotate });
                this.tamano = tamanoHoja(base.width, base.height);
                const tira1 = this.orilla ? base.width * TIRA : 0;
                const [w1, h1] = [base.width, base.height + tira1];
                const de_lado = this.giro === 90 || this.giro === 270;
                const escala = de_lado
                    ? Math.min(ANCHO / h1, ALTO / w1)
                    : Math.min(ANCHO / w1, ALTO / h1);
                const vista = pag.getViewport({ scale: escala, rotation: pag.rotate });

                const hoja = document.createElement('canvas');
                hoja.width = Math.round(w1 * escala);
                hoja.height = Math.round(h1 * escala);
                const ctx = hoja.getContext('2d');
                ctx.fillStyle = '#fff';
                ctx.fillRect(0, 0, hoja.width, hoja.height);
                tarea = pag.render({ canvasContext: ctx, viewport: vista });
                await tarea.promise;
                tarea = null;
                if (this.orilla) marcarOrilla(ctx, vista.width, vista.height, escala, hoja.height - vista.height, this.tamano.nombre);

                const lienzo = this.$refs.lienzo;
                lienzo.width = de_lado ? hoja.height : hoja.width;
                lienzo.height = de_lado ? hoja.width : hoja.height;
                const fin = lienzo.getContext('2d');
                fin.save();
                fin.translate(lienzo.width / 2, lienzo.height / 2);
                fin.rotate((this.giro * Math.PI) / 180);
                fin.drawImage(hoja, -hoja.width / 2, -hoja.height / 2);
                fin.restore();
                this.pintando = false;
            } catch (err) {
                // Otra página pidió pintarse antes de terminar esta: esa apaga `pintando`.
                if (err?.name === 'RenderingCancelledException') return;
                console.error(err);
                this.pintando = false;
                this.error = 'No se pudo pintar esa página.';
            }
        },

        async mostrar() {
            this.error = '';
            this.aviso = '';
            this.enviando = true;
            try {
                const blob = await new Promise((ok) => this.$refs.lienzo.toBlob(ok, 'image/jpeg', 0.9));
                if (!blob) throw new Error('canvas vacío');
                if (blob.size > maxMb * 1024 * 1024) {
                    this.error = `La imagen pesa más de ${maxMb} MB.`;
                    return;
                }
                const datos = new FormData();
                datos.append('imagen', blob, 'pagina.jpg');
                const r = await fetch('/kiosko/mostrar', { method: 'POST', body: datos });
                if (r.status === 403) {
                    this.error = 'Esta computadora no está activada para el kiosko.';
                } else if (!r.ok) {
                    this.error = 'No se pudo mandar. Intenta de nuevo.';
                } else {
                    this.aviso = `✅ En el kiosko: página ${this.pagina}. Se quita sola en 3 minutos.`;
                }
            } catch (err) {
                console.error(err);
                this.error = 'No se pudo mandar. ¿Hay internet?';
            } finally {
                this.enviando = false;
            }
        },

        async quitar() {
            this.error = '';
            try {
                const r = await fetch('/kiosko/mostrar/quitar', { method: 'POST' });
                this.aviso = r.ok ? 'Listo: el kiosko volvió a lo de siempre.' : '';
                if (!r.ok) this.error = 'No se pudo quitar.';
            } catch {
                this.error = 'No se pudo quitar. ¿Hay internet?';
            }
        },
    };
    });
});
