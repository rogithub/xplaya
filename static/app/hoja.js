// Cómo se ve una hoja en el kiosko ("Mostrar en el kiosko", routes/kiosko_mostrar.rs). Lo usan
// la vista previa de la PC (kiosko_mostrar.js) y el kiosko (kioskoMostrar en app.js), para que
// lo que se ve en la PC sea lo mismo que sale en la pantalla, venga de la PC o de la API.
//
// La página llega limpia y derecha; aquí se le marca la orilla que no se imprime, se le pone la
// leyenda abajo y se gira. `forma` es la del servidor: { ancho_pt, alto_pt, giro, orilla }.
(() => {
    // La imagen final cabe en esto (la Elo es de 1920×1080; un poco más para que se lea nítido).
    // Lo mismo que ANCHO y ALTO en kiosko_mostrar.rs.
    const ANCHO = 2400;
    const ALTO = 1350;
    // Alto de la tira de la leyenda, en proporción al ancho de la hoja (TIRA en el servidor).
    const TIRA = 0.08;
    // Lo que no imprime ninguna de las impresoras de la tienda: la prueba de márgenes del
    // 2026-12-10 dio 3 a 5 mm según la orilla y la impresora (R1, R2, K1, K2); 5 mm cubre a todas.
    const ORILLA_MM = 5;

    // Puntos PDF → px para que la hoja (con su tira y ya girada) quepa en ANCHO×ALTO.
    function escala({ ancho_pt, alto_pt, giro, orilla }) {
        const [w, h] = [ancho_pt, alto_pt + (orilla ? ancho_pt * TIRA : 0)];
        return giro === 90 || giro === 270
            ? Math.min(ANCHO / h, ALTO / w)
            : Math.min(ANCHO / w, ALTO / h);
    }

    // Nombre y medidas de la hoja. `hojas`: [[nombre, ancho_mm, alto_mm], …] (HOJAS del
    // servidor). `conocida`: es una de ellas, derecha o acostada, con 2 mm de tolerancia.
    function tamano(ancho_pt, alto_pt, hojas) {
        const mm = (pt) => Math.round((pt * 25.4) / 72);
        const [w, h] = [mm(ancho_pt), mm(alto_pt)];
        const [chico, grande] = w < h ? [w, h] : [h, w];
        const hoja = hojas.find(([, a, b]) => Math.abs(chico - a) <= 2 && Math.abs(grande - b) <= 2);
        const medidas = `${w} × ${h} mm`;
        return hoja
            ? { nombre: hoja[0], texto: `${hoja[0]} · ${medidas}`, conocida: true }
            : { nombre: medidas, texto: medidas, conocida: false };
    }

    // La franja de ORILLA_MM en las cuatro orillas (ancho × alto en px, `px_pt` px por punto),
    // rayada en rojo con su borde punteado, y la leyenda en la tira de `tira` px de abajo.
    function marcarOrilla(ctx, ancho, alto, px_pt, tira, nombre) {
        const b = ORILLA_MM * (72 / 25.4) * px_pt;   // mm → puntos PDF → px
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
        ctx.fillText(`${nombre} · La orilla rayada (5 mm) no sale al imprimir`, ancho / 2, alto + tira / 2, ancho * 0.94);
    }

    // Pinta en `destino` (un canvas) la página `fuente` (canvas o imagen, limpia y derecha) como
    // sale en el kiosko. `nombre`: el de la hoja para la leyenda ("Carta").
    function componer(destino, fuente, forma, nombre) {
        const ancho = fuente.naturalWidth || fuente.width;
        const alto = fuente.naturalHeight || fuente.height;
        const tira = forma.orilla ? Math.round(ancho * TIRA) : 0;
        // Primero derecha, en un canvas aparte; luego se gira completa (la leyenda con ella).
        const hoja = document.createElement('canvas');
        hoja.width = ancho;
        hoja.height = alto + tira;
        const ctx = hoja.getContext('2d');
        ctx.fillStyle = '#fff';
        ctx.fillRect(0, 0, ancho, alto);
        ctx.drawImage(fuente, 0, 0, ancho, alto);
        if (forma.orilla) marcarOrilla(ctx, ancho, alto, ancho / forma.ancho_pt, tira, nombre);

        const de_lado = forma.giro === 90 || forma.giro === 270;
        destino.width = de_lado ? hoja.height : hoja.width;
        destino.height = de_lado ? hoja.width : hoja.height;
        const fin = destino.getContext('2d');
        fin.save();
        fin.translate(destino.width / 2, destino.height / 2);
        fin.rotate((forma.giro * Math.PI) / 180);
        fin.drawImage(hoja, -hoja.width / 2, -hoja.height / 2);
        fin.restore();
    }

    window.Hoja = { escala, tamano, componer };
})();
