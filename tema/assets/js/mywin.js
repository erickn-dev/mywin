/**
 * MyWin · o que a página demonstra: troca de tema, notch, barra, widgets e relógio.
 * Nada aqui é enviado a lugar nenhum: o que a pessoa muda vale só na aba aberta.
 */
(() => {
  const raiz = document.documentElement
  const $ = (s, e = document) => e.querySelector(s), $$ = (s, e = document) => [...e.querySelectorAll(s)]
  const calmo = matchMedia("(prefers-reduced-motion: reduce)").matches

  // ---- temas
  const mesa = $("[data-mesa]"), fundo = mesa && $(".mesa-fundo", mesa), pausar = $("[data-pausar]")
  let parado = calmo, atual = $(".tema-botao[data-cena]")
  function trocarFundo(b) {
    const src = parado ? b.dataset.fixo : b.dataset.anim, img = new Image()
    img.alt = ""
    img.src = src
    img.decode().catch(() => {}).then(() => {
      if (atual !== b || src !== (parado ? b.dataset.fixo : b.dataset.anim)) return
      const p = document.createElement("picture")
      p.className = "entra"
      p.append(img)
      fundo.append(p)
      setTimeout(() => { while (fundo.children.length > 1 && fundo.firstChild !== p) fundo.firstChild.remove() }, 600)
    })
  }
  function tema(b) {
    if (b === atual) return
    atual = b
    $$(".tema-botao[data-cena]").forEach((o) => o.setAttribute("aria-pressed", o === b))
    const [p, bo, a, t] = b.dataset.cores.split(" ")
    for (const [k, v] of Object.entries({ "--t-painel": p, "--t-borda": bo, "--t-acento": a, "--t-texto": t, "--cena": `url("${b.dataset.fixo}")` })) raiz.style.setProperty(k, v)
    trocarFundo(b)
  }
  $$(".tema-botao[data-cena]").forEach((b) => b.addEventListener("click", () => tema(b)))
  const marcaPausa = () => {
    pausar.setAttribute("aria-pressed", parado)
    pausar.setAttribute("aria-label", parado ? "Animar o wallpaper" : "Parar o wallpaper")
    $(".dica", pausar).textContent = parado ? "Animar" : "Parar"
  }
  if (pausar) {
    marcaPausa()
    pausar.addEventListener("click", () => { parado = !parado; marcaPausa(); if (atual) trocarFundo(atual) })
  }

  // ---- relógio
  const hora = () => {
    const d = new Date(), z = (n) => String(n).padStart(2, "0")
    $$("[data-hora]").forEach((e) => { e.textContent = z(d.getHours()) + ":" + z(d.getMinutes()) })
    const dia = d.toLocaleDateString("pt-BR", { weekday: "long" }).replace("-feira", ""), mes = d.toLocaleDateString("pt-BR", { month: "short" }).replace(".", "")
    $$("[data-data]").forEach((e) => { e.textContent = dia + ", " + d.getDate() + " " + mes })
  }
  hora()
  setInterval(hora, 5000)

  // ---- notch
  const notch = $("[data-notch]")
  if (notch) {
    const abas = $$("[role=tab]", notch), corpo = $(".notch-corpo", notch), nome = $("[data-nome]", notch), casos = $$(".situacao")
    const abrir = (id) => {
      const painel = $("#painel-" + id)
      if (!painel) return
      abas.forEach((a) => { const s = a.dataset.aba === id; a.setAttribute("aria-selected", s); a.tabIndex = s ? 0 : -1; if (s) nome.textContent = a.getAttribute("aria-label") })
      $$("[role=tabpanel]", notch).forEach((p) => p.classList.toggle("ativo", p === painel))
      corpo.style.setProperty("--alt", painel.offsetHeight + "px")
    }
    const caso = (b) => { casos.forEach((c) => c.setAttribute("aria-pressed", c === b)); abrir(b.dataset.aba) }
    abrir(notch.dataset.inicial)
    addEventListener("resize", () => abrir($("[aria-selected=true]", notch).dataset.aba))
    document.fonts?.ready.then(() => abrir($("[aria-selected=true]", notch).dataset.aba))

    // passa sozinha pelas situações até a pessoa mexer
    const cena = $(".cena-notch")
    let mexeu = calmo, vendo = false, n = 0
    new IntersectionObserver(([e]) => { vendo = e.isIntersecting }, { threshold: 0.4 }).observe(cena)
    for (const ev of ["pointerdown", "keydown", "focusin"]) cena.addEventListener(ev, () => { mexeu = true })
    setInterval(() => { if (!mexeu && vendo && !document.hidden && !cena.matches(":hover")) caso(casos[(n = (n + 1) % casos.length)]) }, 4200)

    casos.forEach((c) => c.addEventListener("click", () => caso(c)))
    abas.forEach((a, i) => {
      a.addEventListener("click", () => abrir(a.dataset.aba))
      a.addEventListener("keydown", (e) => {
        const p = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: abas.length - 1 }[e.key]
        if (p === undefined) return
        e.preventDefault()
        const o = abas[(p + abas.length) % abas.length]
        o.focus()
        abrir(o.dataset.aba)
      })
    })
    $("[data-tocar]").addEventListener("click", (e) => { const b = e.currentTarget; b.setAttribute("aria-pressed", b.getAttribute("aria-pressed") !== "true") })
    $$("input[type=range]", notch).forEach((r) => r.addEventListener("input", () => r.style.setProperty("--v", r.value + "%")))
    $$("[data-min]").forEach((b) => b.addEventListener("click", () => {
      $$("[data-min]").forEach((o) => o.classList.toggle("ok", o === b))
      const d = new Date(Date.now() + b.dataset.min * 6e4)
      $("[data-lembrete]").textContent = "Beber água às " + d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" })
    }))

    // print: arrastar solta o caminho no terminal, clicar "copia"
    const terminal = $("[data-terminal]"), digitado = $("[data-digitado]"), dica = $("[data-dica]")
    let escrita
    const digitar = (t) => {
      clearInterval(escrita)
      dica.textContent = ""
      if (calmo) { digitado.textContent = t; return }
      let i = 0
      escrita = setInterval(() => { digitado.textContent = t.slice(0, (i += 2)); if (i >= t.length) clearInterval(escrita) }, 16)
    }
    const dentro = (x, y) => { const r = terminal.getBoundingClientRect(); return x > r.left && x < r.right && y > r.top && y < r.bottom }
    $$(".n-print").forEach((p) => {
      const rotulo = $("span", p)
      let ini, voo, arrastou = false
      p.addEventListener("pointerdown", (e) => { if (e.button) return; ini = [e.clientX, e.clientY]; arrastou = false; p.setPointerCapture(e.pointerId) })
      p.addEventListener("pointermove", (e) => {
        if (!ini) return
        const r = p.getBoundingClientRect()
        if (!voo) {
          if (Math.hypot(e.clientX - ini[0], e.clientY - ini[1]) < 6) return
          arrastou = true
          voo = p.cloneNode(false)
          voo.className = "n-print voando"
          voo.removeAttribute("aria-label")
          voo.style.width = r.width + "px"
          document.body.append(voo)
        }
        voo.style.left = e.clientX - r.width / 2 + "px"
        voo.style.top = e.clientY - r.height / 2 + "px"
        terminal.classList.toggle("alvo", dentro(e.clientX, e.clientY))
      })
      const fim = (e) => {
        ini = null
        terminal.classList.remove("alvo")
        if (!voo) return
        const v = voo, r = p.getBoundingClientRect()
        voo = null
        if (e.type === "pointerup" && dentro(e.clientX, e.clientY)) { v.remove(); digitar(p.dataset.print); return }
        v.classList.add("volta")
        v.style.left = r.left + "px"
        v.style.top = r.top + "px"
        setTimeout(() => v.remove(), 360)
      }
      p.addEventListener("pointerup", fim)
      p.addEventListener("pointercancel", fim)
      p.addEventListener("click", () => {
        if (arrastou) { arrastou = false; return }
        p.classList.add("ok")
        rotulo.textContent = "Copiado!"
        setTimeout(() => { p.classList.remove("ok"); rotulo.textContent = "Arraste" }, 1400)
      })
    })
  }

  // ---- barra
  const form = $("[data-opcoes]"), barra = $("[data-barra]")
  if (form && barra) {
    form.addEventListener("submit", (e) => e.preventDefault())
    form.addEventListener("input", ({ target: t }) => {
      if (t.type === "radio") { barra.dataset[t.name] = t.value; return }
      barra.style.setProperty("--" + t.name, t.value + "px")
      t.style.setProperty("--v", (t.value / t.max) * 100 + "%")
      $("output", t.closest("label")).textContent = t.value + " px"
    })
  }

  // ---- widgets
  const area = $("[data-visual]")
  if (area) {
    $$("input[name=visual]", area).forEach((r) => r.addEventListener("change", () => { area.dataset.visual = r.value }))
    const usos = $$("[data-uso]", area)
    let visivel = false
    new IntersectionObserver(([e]) => { visivel = e.isIntersecting }).observe(area)
    if (!calmo) setInterval(() => {
      if (!visivel || document.hidden) return
      usos.forEach((u) => {
        const v = Math.round(+u.dataset.uso + (Math.random() - 0.5) * 10)
        u.textContent = v + "%"
        $("i", u.closest("p").nextElementSibling).style.setProperty("--v", v / 100)
      })
    }, 2200)
  }
})()
