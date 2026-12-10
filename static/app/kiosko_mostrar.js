// "Mostrar en el kiosko" en la PC de la papelería (templates/app/kiosko_mostrar.html,
// routes/kiosko_mostrar.rs). pdf.js abre el PDF aquí y pinta la página elegida en un canvas del
// tamaño de la Elo; ese canvas, en JPEG, es lo único que se sube. pdf.js se carga desde el CDN
// la primera vez que se elige un PDF (build "legacy": funciona en navegadores no tan nuevos).
const PDFJS = 'https://cdn.jsdelivr.net/npm/pdfjs-dist@4.10.38/legacy/build/';

// La Elo es de 1920×1080; un poco más, para que el texto chico se lea nítido.
const ANCHO = 2400;
const ALTO = 1350;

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
        giro: 0,            // 0, 90 o 270: lo que pdf.js gira la página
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

        // La página, ya girada, lo más grande que quepa en ANCHO×ALTO.
        async pintar() {
            if (!pdf) return;
            this.aviso = '';
            this.pintando = true;
            if (tarea) tarea.cancel();
            try {
                const pag = await pdf.getPage(this.pagina);
                const base = pag.getViewport({ scale: 1, rotation: (pag.rotate + this.giro) % 360 });
                const escala = Math.min(ANCHO / base.width, ALTO / base.height);
                const vista = pag.getViewport({ scale: escala, rotation: (pag.rotate + this.giro) % 360 });
                const lienzo = this.$refs.lienzo;
                lienzo.width = Math.round(vista.width);
                lienzo.height = Math.round(vista.height);
                const ctx = lienzo.getContext('2d');
                ctx.fillStyle = '#fff';
                ctx.fillRect(0, 0, lienzo.width, lienzo.height);
                tarea = pag.render({ canvasContext: ctx, viewport: vista });
                await tarea.promise;
                tarea = null;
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
