// Palette bar: one picture for the Bluetooth pill, which SketchyBar can't draw itself.
// osascript -l JavaScript rings.js <look> <type> <percent> <fill> <track> <out.png> <points>
//   look: ring (a circle, middle left empty for the item's icon) | shape (the device's outline)
//     | line (a bar 3 points high, for under the icon and number)
//   type: headset|speaker|keyboard|mouse|trackpad|other (line ignores it)    percent: 0-100
//   fill, track: 0xAARRGGBB, as SketchyBar writes colours
//   points: the ring's diameter or the shape's height, 8-64 (a shape is 10:9 as wide);
//     the line's width, 8-640
// Drawn at 2x (show with background.image.scale=0.5). A ring and a shape fill clockwise from
// the top, the line from the left.
// Silent on success; bad arguments: one line on stderr, exit 1. Arguments are only data.
ObjC.import('stdlib');
ObjC.import('stdio');
ObjC.import('unistd');
ObjC.import('Foundation');
ObjC.import('CoreGraphics');
ObjC.import('ImageIO');

// Line widths in pixels at 18 points; they grow and shrink with the size asked for.
const BASE = 18;
const RING = { line: 3.6, margin: 0.2 };
const SHAPE = { line: 3.2, detail: 2.2, margin: 0.4 };
// Pixels.
const BAR = { height: 6, radius: 2 };

// type: [outline, still details drawn in the track colour]. 24x24, y down; each outline is one
// closed line that starts at the top and runs clockwise. Only absolute M L H V C S Q Z and
// relative h v are read.
const SHAPES = {
  headset: ['M12 2.5C17.8 2.5 22 6.8 22 12.5V18.5Q22 21.5 19 21.5H18Q16 21.5 16 19.5V15Q16 13 18 13H18.3C18 9.2 15.4 7 12 7S6 9.2 5.7 13H6Q8 13 8 15V19.5Q8 21.5 6 21.5H5Q2 21.5 2 18.5V12.5C2 6.8 6.2 2.5 12 2.5Z', ''],
  speaker: ['M13.5 5.6L20 2.5V21.5L10 16.5H3.5V7.5H10Z', ''],
  keyboard: ['M12 5.5H19.5Q22.5 5.5 22.5 8.5V15.5Q22.5 18.5 19.5 18.5H4.5Q1.5 18.5 1.5 15.5V8.5Q1.5 5.5 4.5 5.5Z', 'M5.5 10h.1M9.8 10h.1M14.1 10h.1M18.4 10h.1M8 14.3h8'],
  mouse: ['M12 2C15.9 2 18.5 4.8 18.5 8.5V15.5C18.5 19.2 15.9 22 12 22S5.5 19.2 5.5 15.5V8.5C5.5 4.8 8.1 2 12 2Z', 'M12 6.2V10.2'],
  trackpad: ['M12 4H18Q21.5 4 21.5 7.5V16.5Q21.5 20 18 20H6Q2.5 20 2.5 16.5V7.5Q2.5 4 6 4Z', 'M6.5 15.5h11'],
  // A circle round the Bluetooth rune.
  other: ['M12 1.5C17.8 1.5 22.5 6.2 22.5 12S17.8 22.5 12 22.5S1.5 17.8 1.5 12S6.2 1.5 12 1.5Z', 'M8.8 8.8L15 15L12 17.6V6.4L15 9L8.8 15.2'],
};
// look: the seventh argument's range.
const LOOKS = { ring: [8, 64], shape: [8, 64], line: [8, 640] };

function fail(why) {
  const line = $('rings.js: ' + why + '\n').dataUsingEncoding($.NSUTF8StringEncoding);
  $.NSFileHandle.fileHandleWithStandardError.writeData(line);
  $.exit(1);
}

function colour(text) {
  if (!/^0x[0-9a-fA-F]{8}$/.test(text)) fail('a colour must be 0xAARRGGBB');
  const [a, r, g, b] = [2, 4, 6, 8].map((i) => parseInt(text.slice(i, i + 2), 16) / 255);
  return { r, g, b, a };
}

// Path text to polylines (one per M), curves cut into short straight pieces.
function lines(path) {
  const words = path.match(/[A-Za-z]|-?(\d*\.\d+|\d+)/g) || [];
  const out = [];
  let at = 0, op = '', x = 0, y = 0, line = null, control = null;
  const number = () => Number(words[at++]);
  const to = (nx, ny) => { x = nx; y = ny; line.push([x, y]); };
  const curve = (points) => {
    // de Casteljau: works for both the quadratic and the cubic curves.
    const from = [[x, y], ...points];
    for (let step = 1; step <= 24; step++) {
      let p = from;
      const t = step / 24;
      while (p.length > 1) {
        p = p.slice(1).map((q, i) => [p[i][0] + (q[0] - p[i][0]) * t, p[i][1] + (q[1] - p[i][1]) * t]);
      }
      line.push(p[0]);
    }
    [x, y] = points[points.length - 1];
  };
  const pair = () => [number(), number()];
  while (at < words.length) {
    if (/[A-Za-z]/.test(words[at])) op = words[at++];
    let next = null;
    if (op === 'M') { [x, y] = pair(); line = [[x, y]]; out.push(line); }
    else if (op === 'L') to(...pair());
    else if (op === 'H') to(number(), y);
    else if (op === 'V') to(x, number());
    else if (op === 'h') to(x + number(), y);
    else if (op === 'v') to(x, y + number());
    else if (op === 'Q') curve([pair(), pair()]);
    else if (op === 'C') { const c1 = pair(); next = pair(); curve([c1, next, pair()]); }
    else if (op === 'S') {
      const c1 = control ? [2 * x - control[0], 2 * y - control[1]] : [x, y];
      next = pair();
      curve([c1, next, pair()]);
    } else if (op === 'Z') to(...line[0]);
    else fail('unreadable outline');
    control = next;
  }
  return out;
}

// The first `share` (0 to 1) of a polyline, by length.
function start(line, share) {
  const length = (i) => Math.hypot(line[i][0] - line[i - 1][0], line[i][1] - line[i - 1][1]);
  let left = 0;
  for (let i = 1; i < line.length; i++) left += length(i);
  left *= share;
  const part = [line[0]];
  for (let i = 1; i < line.length && left > 0; i++) {
    const l = length(i);
    const t = l > left ? left / l : 1;
    const [px, py] = line[i - 1];
    part.push([px + (line[i][0] - px) * t, py + (line[i][1] - py) * t]);
    left -= l;
  }
  return part;
}

function stroke(context, polylines, c, width, closed) {
  $.CGContextSetRGBStrokeColor(context, c.r, c.g, c.b, c.a);
  $.CGContextSetLineWidth(context, width);
  for (const line of polylines) {
    $.CGContextMoveToPoint(context, line[0][0], line[0][1]);
    for (const [px, py] of line.slice(1)) $.CGContextAddLineToPoint(context, px, py);
    if (closed) $.CGContextClosePath(context);
  }
  $.CGContextStrokePath(context);
}

// The outline and details in picture pixels (y up, as CoreGraphics counts).
function ringLines(points) {
  const scale = points / BASE, size = 2 * points, line = RING.line * scale;
  const middle = size / 2, radius = middle - line / 2 - RING.margin * scale, steps = 180;
  const outline = [];
  for (let i = 0; i <= steps; i++) {
    const angle = (2 * Math.PI * i) / steps;
    outline.push([middle + radius * Math.sin(angle), middle + radius * Math.cos(angle)]);
  }
  return { width: size, height: size, line, outline, details: [], detail: 0 };
}

function shapeLines(type, points) {
  const grow = points / BASE;
  const width = 2 * Math.round((points * 10) / 9), height = 2 * points;
  const [path, extra] = SHAPES[type];
  const outline = lines(path)[0];
  // Each outline is scaled as large as the picture holds, and centred.
  const xs = outline.map((p) => p[0]), ys = outline.map((p) => p[1]);
  const left = Math.min(...xs), right = Math.max(...xs);
  const top = Math.min(...ys), bottom = Math.max(...ys);
  const room = (SHAPE.line + SHAPE.margin) * grow;
  const scale = Math.min((width - room) / (right - left), (height - room) / (bottom - top));
  const place = ([px, py]) => [
    width / 2 + (px - (left + right) / 2) * scale,
    height / 2 - (py - (top + bottom) / 2) * scale,
  ];
  return {
    width, height, line: SHAPE.line * grow, detail: SHAPE.detail * grow,
    outline: outline.map(place),
    details: lines(extra).map((l) => l.map(place)),
  };
}

function canvas(width, height) {
  return $.CGBitmapContextCreate(null, width, height, 8, 0,
    $.CGColorSpaceCreateDeviceRGB(), $.kCGImageAlphaPremultipliedLast);
}

function outlinePicture(picture, share, fill, track) {
  const context = canvas(picture.width, picture.height);
  $.CGContextSetLineCap(context, $.kCGLineCapRound);
  $.CGContextSetLineJoin(context, $.kCGLineJoinRound);
  // A full outline gets no track under it: its soft edges would show the track colour.
  if (share < 1) stroke(context, [picture.outline], track, picture.line, true);
  stroke(context, picture.details, track, picture.detail, false);
  if (share === 1) stroke(context, [picture.outline], fill, picture.line, true);
  else if (share > 0) stroke(context, [start(picture.outline, share)], fill, picture.line, false);
  return context;
}

// The track with its fill on top, both cut to the same rounded bar: the filled part ends
// straight, and nothing of one colour shows around the other.
function barPicture(points, share, fill, track) {
  const width = 2 * points, height = BAR.height;
  const context = canvas(width, height);
  const whole = $.CGRectMake(0, 0, width, height);
  $.CGContextAddPath(context, $.CGPathCreateWithRoundedRect(whole, BAR.radius, BAR.radius, null));
  $.CGContextClip(context);
  const end = Math.round(width * share);
  const paint = (c, from, to) => {
    if (to <= from) return;
    $.CGContextSetRGBFillColor(context, c.r, c.g, c.b, c.a);
    $.CGContextFillRect(context, $.CGRectMake(from, 0, to - from, height));
  };
  paint(fill, 0, end);
  paint(track, end, width);
  return context;
}

// Encoded in memory first: NSData says whether the write worked.
function save(image, out) {
  const data = $.NSMutableData.data;
  const png = $.CGImageDestinationCreateWithData(data, $('public.png'), 1, null);
  $.CGImageDestinationAddImage(png, image, null);
  const tmp = out + '.tmp';
  if (!$.CGImageDestinationFinalize(png) || !data.writeToFileAtomically(tmp, false)
      || $.rename(tmp, out) !== 0) {
    $.unlink(tmp);
    fail('cannot write the picture');
  }
}

function run(argv) {
  if (argv.length !== 7) fail('usage: <ring|shape|line> <type> <percent> <fill> <track> <out.png> <points>');
  const [look, type, percentText, fillText, trackText, out, pointsText] = argv;
  if (!Object.keys(LOOKS).includes(look)) fail('look must be ring, shape or line');
  if (look !== 'line' && !Object.keys(SHAPES).includes(type)) fail('unknown device type');
  if (!/^\d{1,3}$/.test(percentText) || Number(percentText) > 100) fail('percent must be 0 to 100');
  const fill = colour(fillText), track = colour(trackText);
  if (out === '') fail('no output path');
  const [least, most] = LOOKS[look];
  const points = Number(pointsText);
  if (!/^\d{1,3}$/.test(pointsText) || points < least || points > most) {
    fail('points must be ' + least + ' to ' + most);
  }

  const share = Number(percentText) / 100;
  let context;
  if (look === 'line') context = barPicture(points, share, fill, track);
  else {
    const picture = look === 'ring' ? ringLines(points) : shapeLines(type, points);
    context = outlinePicture(picture, share, fill, track);
  }
  save($.CGBitmapContextCreateImage(context), out);
}
