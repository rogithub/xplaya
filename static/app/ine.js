// Copia de INE (fotos_ine.html, routes/fotos.rs). Frente y vuelta con la cámara (o fotos que ya
// tenga), se ajustan las 4 esquinas, y sale un PDF carta con los dos lados a tamaño real
// (hoja_ine.js). Las fotos no salen del celular ni se guardan: traen CURP, domicilio y firma.
document.addEventListener('alpine:init', () => {
    const MAX_LADO = 2400;   // px de la foto con la que se trabaja: de sobra para la tarjeta a 400 dpi
    const ORILLA = .1;       // lo que se toma alrededor del marco, para poder corregir las esquinas

    Alpine.data('copiaIne', () => {
        // Fuera de lo que Alpine vigila: son canvas, y envueltos en su Proxy no se pueden dibujar.
        const fuentes = [null, null];   // la foto de cada lado
        let nueva = null;               // la que se está ajustando; pasa a `fuentes` con "Listo"
        const rectas = [null, null];    // ya enderezada, a color
        let pdfBlob = null;
        let stream = null;
        let turno = 0;                  // descarta un PDF que terminó tarde (cambió de color mientras)

        return {
            lados: [
                { nombre: 'Frente', pista: 'El lado de la foto' },
                { nombre: 'Vuelta', pista: 'El lado de atrás' },
            ],
            lado: 0,
            paso: 'inicio',             // inicio → camara → esquinas → hoja
            error: '',

            // Cámara
            iniciando: false,
            camaraError: '',
            cont: { w: 0, h: 0 },
            conCamara: false,           // el frente se tomó con la cámara: sigue directo con la vuelta

            // Esquinas, en px de la foto
            foto: { w: 1, h: 1 },
            puntos: [],
            guardados: [null, null],
            agarrada: null,

            // Hoja
            bn: true,
            urls: ['', ''],
            armando: false,
            puedeCompartir: false,

            hecho(i) { return !!this.guardados[i]; },

            // ── Cámara ─────────────────────────────────────────────────────
            async abrirCamara(i) {
                this.lado = i;
                this.error = '';
                this.camaraError = '';
                this.iniciando = true;
                this.paso = 'camara';
                await this.$nextTick();
                this.medirCamara();
                try {
                    const nuevo = await camaraEncender('environment', 2560, 1440);
                    // Se salió de la cámara mientras el celular pedía permiso.
                    if (this.paso !== 'camara') { nuevo.getTracks().forEach((p) => p.stop()); return; }
                    this.apagarCamara();
                    stream = nuevo;
                    this.$refs.video.srcObject = nuevo;
                    await this.$refs.video.play().catch(() => {});
                } catch (e) {
                    this.camaraError = camaraMensaje(e);
                } finally {
                    this.iniciando = false;
                }
            },
            medirCamara() {
                const c = this.$refs.camara;
                this.cont = { w: c.clientWidth, h: c.clientHeight };
            },
            rect() {
                const { w: cw, h: ch } = this.cont;
                const aspecto = HojaIne.TARJETA.w / HojaIne.TARJETA.h;
                const w = Math.min(cw * .92, ch * .5 * aspecto);
                const h = w / aspecto;
                return { left: (cw - w) / 2, top: (ch - h) / 2, w, h };
            },
            ventana() {
                const r = this.rect();
                return `left:${r.left}px;top:${r.top}px;width:${r.w}px;height:${r.h}px`;
            },
            apagarCamara() {
                stream?.getTracks().forEach((p) => p.stop());
                stream = null;
            },
            cerrarCamara() {
                this.apagarCamara();
                this.paso = 'inicio';
            },
            disparar() {
                const v = this.$refs.video;
                if (!v.videoWidth || !this.cont.w) return;
                const r = camaraRecorte(v, this.cont, this.rect());
                const m = r.w * ORILLA;
                const x = Math.max(0, r.x - m), y = Math.max(0, r.y - m);
                const w = Math.min(v.videoWidth, r.x + r.w + m) - x;
                const h = Math.min(v.videoHeight, r.y + r.h + m) - y;
                const c = HojaIne.lienzo(Math.round(w), Math.round(h));
                c.getContext('2d').drawImage(v, x, y, w, h, 0, 0, c.width, c.height);
                this.apagarCamara();
                this.conCamara = true;
                const izq = r.x - x, arr = r.y - y;
                this.abrirEsquinas(c, [
                    { x: izq, y: arr }, { x: izq + r.w, y: arr },
                    { x: izq + r.w, y: arr + r.h }, { x: izq, y: arr + r.h },
                ]);
            },

            async elegida(e, i) {
                const archivo = e.target.files[0];
                e.target.value = '';
                if (!archivo) return;
                this.lado = i;
                this.error = '';
                this.conCamara = false;
                this.apagarCamara();
                const url = URL.createObjectURL(archivo);
                try {
                    const im = new Image();
                    await new Promise((ok, mal) => { im.onload = ok; im.onerror = mal; im.src = url; });
                    const k = Math.min(1, MAX_LADO / Math.max(im.naturalWidth, im.naturalHeight));
                    const c = HojaIne.lienzo(Math.round(im.naturalWidth * k), Math.round(im.naturalHeight * k));
                    const ctx = c.getContext('2d');
                    ctx.imageSmoothingQuality = 'high';
                    ctx.drawImage(im, 0, 0, c.width, c.height);
                    // Sin saber dónde está la credencial: un marco de su forma, al centro.
                    const aspecto = HojaIne.TARJETA.w / HojaIne.TARJETA.h;
                    const w = Math.min(c.width * .85, c.height * .85 * aspecto), h = w / aspecto;
                    const x = (c.width - w) / 2, y = (c.height - h) / 2;
                    this.abrirEsquinas(c, [{ x, y }, { x: x + w, y }, { x: x + w, y: y + h }, { x, y: y + h }]);
                } catch {
                    this.error = 'No pudimos abrir esa foto. Prueba con otra (JPG o PNG).';
                    this.paso = 'inicio';
                } finally {
                    URL.revokeObjectURL(url);
                }
            },

            // ── Esquinas ───────────────────────────────────────────────────
            abrirEsquinas(canvas, puntos) {
                nueva = canvas;
                this.puntos = puntos;
                this.error = '';
                this.paso = 'esquinas';
                this.pintarFoto();
            },
            corregir(i) {
                this.lado = i;
                this.abrirEsquinas(fuentes[i], this.guardados[i].map((p) => ({ ...p })));
            },
            pintarFoto() {
                const f = nueva;
                this.foto = { w: f.width, h: f.height };
                const c = this.$refs.foto;
                c.width = f.width;
                c.height = f.height;
                c.getContext('2d').drawImage(f, 0, 0);
            },
            poligono() {
                return this.puntos.map((p) => `${(p.x / this.foto.w) * 100},${(p.y / this.foto.h) * 100}`).join(' ');
            },
            lugar(p) { return `left:${(p.x / this.foto.w) * 100}%;top:${(p.y / this.foto.h) * 100}%`; },

            // Se toca donde sea: se mueve la esquina más cercana, lo mismo que el dedo. Así el dedo no
            // la tapa; además la lupa la enseña de cerca.
            tomar(ev) {
                const r = ev.currentTarget.getBoundingClientRect();
                const k = this.foto.w / r.width;
                const x = (ev.clientX - r.left) * k, y = (ev.clientY - r.top) * k;
                const lejos = this.puntos.map((p) => Math.hypot(p.x - x, p.y - y));
                const i = lejos.indexOf(Math.min(...lejos));
                ev.currentTarget.setPointerCapture(ev.pointerId);
                this.agarrada = { i, k, x: ev.clientX, y: ev.clientY, de: { ...this.puntos[i] } };
                this.pintarLupa();
            },
            mover(ev) {
                const a = this.agarrada;
                if (!a) return;
                this.puntos[a.i] = {
                    x: Math.min(this.foto.w, Math.max(0, a.de.x + (ev.clientX - a.x) * a.k)),
                    y: Math.min(this.foto.h, Math.max(0, a.de.y + (ev.clientY - a.y) * a.k)),
                };
                this.pintarLupa();
            },
            soltar() { this.agarrada = null; },
            pintarLupa() {
                const c = this.$refs.lupa, p = this.puntos[this.agarrada.i];
                const veo = this.foto.w * .14;   // px de la foto que caben en la lupa
                const ctx = c.getContext('2d');
                ctx.fillStyle = '#000';
                ctx.fillRect(0, 0, c.width, c.height);
                ctx.drawImage(nueva, p.x - veo / 2, p.y - veo / 2, veo, veo, 0, 0, c.width, c.height);
            },

            // La foto y sus esquinas, un cuarto de vuelta a la derecha.
            girar() {
                const f = nueva;
                const c = HojaIne.lienzo(f.height, f.width);
                const ctx = c.getContext('2d');
                ctx.translate(f.height, 0);
                ctx.rotate(Math.PI / 2);
                ctx.drawImage(f, 0, 0);
                const [ai, ad, bd, bi] = this.puntos.map((p) => ({ x: f.height - p.y, y: p.x }));
                nueva = c;
                this.puntos = [bi, ai, ad, bd];
                this.pintarFoto();
            },

            async listo() {
                const puntos = this.puntos.map((p) => ({ ...p }));
                if (!HojaIne.esquinasValidas(puntos)) {
                    this.error = 'Las esquinas están cruzadas. Pon cada una en su esquina de la credencial.';
                    return;
                }
                this.error = '';
                fuentes[this.lado] = nueva;
                rectas[this.lado] = HojaIne.enderezar(nueva, puntos);
                this.guardados[this.lado] = puntos;
                const falta = this.guardados.findIndex((g) => !g);
                if (falta === -1) {
                    this.paso = 'hoja';
                    await this.armar();
                } else if (this.conCamara) {
                    await this.abrirCamara(falta);
                } else {
                    this.paso = 'inicio';
                }
            },
            salirEsquinas() { this.paso = this.hecho(0) && this.hecho(1) ? 'hoja' : 'inicio'; },

            // ── Hoja ───────────────────────────────────────────────────────
            lugarHoja(i) {
                const l = HojaIne.LUGARES[i], c = HojaIne.CARTA;
                return `left:${(l.x / c.w) * 100}%;top:${(l.y / c.h) * 100}%;width:${(l.w / c.w) * 100}%;height:${(l.h / c.h) * 100}%`;
            },
            // El PDF se arma antes de tocar "Compartir": el celular solo deja compartir justo al tocar.
            async armar() {
                const mio = ++turno;
                this.armando = true;
                this.error = '';
                pdfBlob = null;
                try {
                    const jpegs = await Promise.all(rectas.map((r) => HojaIne.aJpeg(HojaIne.acabado(r, this.bn))));
                    const nuevo = await HojaIne.pdf(jpegs);
                    if (mio !== turno) return;
                    this.urls.forEach((u) => u && URL.revokeObjectURL(u));
                    this.urls = jpegs.map((b) => URL.createObjectURL(b));
                    pdfBlob = nuevo;
                    this.puedeCompartir = !!navigator.canShare?.({ files: [this.archivo()] });
                } catch {
                    if (mio === turno) this.error = 'No pudimos armar la hoja. Intenta de nuevo.';
                } finally {
                    if (mio === turno) this.armando = false;
                }
            },
            color(bn) {
                if (this.bn === bn) return;
                this.bn = bn;
                this.armar();
            },
            archivo() { return new File([pdfBlob], 'copia-ine.pdf', { type: 'application/pdf' }); },
            async compartir() {
                if (!pdfBlob) return;
                try {
                    await navigator.share({ files: [this.archivo()] });
                } catch (e) {
                    if (e.name !== 'AbortError') this.error = 'No se pudo compartir. Guarda el PDF y mándalo desde tus archivos.';
                }
            },
            guardar() {
                if (!pdfBlob) return;
                const url = URL.createObjectURL(pdfBlob);
                const a = document.createElement('a');
                a.href = url;
                a.download = 'copia-ine.pdf';
                document.body.append(a);
                a.click();
                a.remove();
                setTimeout(() => URL.revokeObjectURL(url), 60000);
            },

            init() {
                this.$watch('paso', () => window.scrollTo(0, 0));
                window.addEventListener('resize', () => { if (this.paso === 'camara') this.medirCamara(); });
            },
        };
    });
});
