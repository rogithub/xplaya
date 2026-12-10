// "Mostrar en el kiosko" en la PC de la papelería (templates/app/kiosko_mostrar.html,
// routes/kiosko_mostrar.rs). pdf.js abre el PDF aquí y pinta la página elegida, limpia y derecha;
// eso (en JPEG) y su forma (tamaño, giro, orilla) es lo único que se sube. La vista previa la
// arma `Hoja.componer` (hoja.js), igual que el kiosko. pdf.js se carga desde el CDN la primera
// vez que se elige un PDF (build "legacy": funciona en navegadores no tan nuevos).
const PDFJS = 'https://cdn.jsdelivr.net/npm/pdfjs-dist@4.10.38/legacy/build/';

let pdfjs = null;
async function cargarPdfjs() {
    if (!pdfjs) {
        pdfjs = await import(PDFJS + 'pdf.min.mjs');
        pdfjs.GlobalWorkerOptions.workerSrc = PDFJS + 'pdf.worker.min.mjs';
    }
    return pdfjs;
}

document.addEventListener('alpine:init', () => {
    // `hojas`: HOJAS del servidor, [[nombre, ancho_mm, alto_mm], …].
    Alpine.data('kioskoMostrarPc', (maxMb, hojas) => {
        // Fuera del estado de Alpine: sus proxies rompen los objetos de pdf.js (campos privados).
        let pdf = null;
        let tarea = null;
        const limpia = document.createElement('canvas');   // la página tal cual, la que se sube
        let forma = null;                                   // la de `limpia`

        return {
            nombre: '',
            paginas: 0,
            pagina: 1,
            giro: 0,            // 0, 90 o 270: cuánto se gira la hoja en la pantalla
            orilla: true,       // marcar los 5 mm que las impresoras no imprimen
            tamano: null,       // de la página que se ve: Hoja.tamano()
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

            // La página limpia y derecha, del tamaño para que la hoja ya armada (con su tira y
            // girada) llene la pantalla; luego la vista previa.
            async pintar() {
                if (!pdf) return;
                this.aviso = '';
                this.pintando = true;
                if (tarea) tarea.cancel();
                try {
                    const pag = await pdf.getPage(this.pagina);
                    const base = pag.getViewport({ scale: 1, rotation: pag.rotate });
                    const f = { ancho_pt: base.width, alto_pt: base.height, giro: this.giro, orilla: this.orilla };
                    this.tamano = Hoja.tamano(f.ancho_pt, f.alto_pt, hojas);
                    const vista = pag.getViewport({ scale: Hoja.escala(f), rotation: pag.rotate });
                    limpia.width = Math.round(vista.width);
                    limpia.height = Math.round(vista.height);
                    const ctx = limpia.getContext('2d');
                    ctx.fillStyle = '#fff';
                    ctx.fillRect(0, 0, limpia.width, limpia.height);
                    tarea = pag.render({ canvasContext: ctx, viewport: vista });
                    await tarea.promise;
                    tarea = null;
                    forma = f;
                    Hoja.componer(this.$refs.lienzo, limpia, forma, this.tamano.nombre);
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
                    const blob = await new Promise((ok) => limpia.toBlob(ok, 'image/jpeg', 0.9));
                    if (!blob || !forma) throw new Error('canvas vacío');
                    if (blob.size > maxMb * 1024 * 1024) {
                        this.error = `La imagen pesa más de ${maxMb} MB.`;
                        return;
                    }
                    const datos = new FormData();
                    datos.append('imagen', blob, 'pagina.jpg');
                    datos.append('ancho_pt', forma.ancho_pt);
                    datos.append('alto_pt', forma.alto_pt);
                    datos.append('giro', forma.giro);
                    datos.append('orilla', forma.orilla);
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
