// The PepeResume icon. node packaging/icon.mjs turns it into icon.png, icon-small.png and icon.ico
// Small sizes zoom in on the face and leave the writing out, so they stay clear in the taskbar.
#let small = sys.inputs.at("small", default: "no") == "yes"
#set page(width: 256pt, height: 256pt, margin: 0pt, fill: none)
#let tile = gradient.linear(rgb("#fdf3c7"), rgb("#f4c95d"), angle: 90deg)
#let w = if small { 384pt } else { 292pt }
#box(width: 256pt, height: 256pt, radius: if small { 44pt } else { 58pt }, clip: true, fill: tile, {
  place(dx: if small { -118pt } else { -24pt }, dy: if small { 14pt } else { 26pt }, box(width: w, height: w * 0.84, {
    place(image("pepe.png", width: w))
    // a clean sheet over the writing
    if small { place(dx: w * 0.512, dy: w * 0.462, rect(width: w * 0.215, height: w * 0.2, fill: white)) }
  }))
})
