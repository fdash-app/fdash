/** What the sources of the image viewer plugin answer for chosen images, for the tests of the native image viewer. */

const VIEWER = "plugins/image-viewer/src";

const size = (width, height) => ({ width, height });
const STAGES = [size(640, 700), size(1280, 720), size(2560, 1440), size(412, 839), size(0, 0)];
const IMAGES = [size(4000, 3000), size(3000, 4000), size(320, 200), size(1, 1), size(6000, 500), size(0, 10)];
const RATIOS = [0, 1, 1.25, 1.5, 2, 2.625];
const EDGES = [128, 256, 512, 1024, 2048];
const SCALES = [0.05, 0.1, 0.24, 0.25, 1 / 3, 0.45, 0.9999999, 1, 1.4, 3, 15.9, 16];

const NAMES = [
  "photo10.jpg",
  "photo2.jpg",
  "Photo1.JPG",
  "photo2.png",
  "žába.webp",
  "Zebra.gif",
  "ábel.avif",
  "abel.bmp",
  "ABEL.svg",
  "icon.ico",
  ".jpg",
  ".hidden.png",
  ".shown.png",
  "notes.txt",
  "archive.jpg.zip",
  "jpeg",
  "名前.jpeg",
  "a b.png",
  "a-b.png",
];

/** The index a step leads to among `count` images; the ends of the folder stop it. */
function stepped(stepTo, index, count, step) {
  const image = (at) => (at >= 0 && at < count ? { displayName: String(at) } : undefined);
  const around = {
    index,
    count,
    first: image(0),
    previous: image(index - 1),
    next: image(index + 1),
    last: image(count - 1),
  };
  return stepTo(around, image(index), step)?.around.index ?? index;
}

function siblings({ imageSiblings, isImageName }, { stepTo }) {
  const entries = NAMES.map((name) => ({
    path: name,
    displayName: name,
    kind: name === "icon.ico" ? "directory" : "file",
    isHidden: name.startsWith("."),
  }));
  const steps = [-1, 1, "first", "last"];
  return {
    entries: entries.map(({ displayName, kind, isHidden }) => ({ displayName, kind, isHidden })),
    shown: ".shown.png",
    images: imageSiblings(entries, (entry) => entry.path === ".shown.png").map((entry) => entry.displayName),
    names: NAMES.map((name) => [name, isImageName(name)]),
    steps: [1, 2, 3].flatMap((count) =>
      Array.from({ length: count }, (_, index) =>
        steps.map((step) => [index, count, step, stepped(stepTo, index, count, step)]),
      ).flat(),
    ),
  };
}

/** The plugin orders names by the language of the browser; the vectors do so by English on every machine. */
async function inEnglish(load) {
  const { Collator } = Intl;
  Intl.Collator = function EnglishCollator(_, options) {
    return new Collator("en", options);
  };
  try {
    return await load();
  } finally {
    Intl.Collator = Collator;
  }
}

export async function imageVectors(load) {
  const from = (name) => load(`${VIEWER}/${name}.ts`);
  const { scaleOf, stepZoom, savedZoom, percent, FIT } = await from("zoom");
  const { fittedSize, askAgain, neededEdge, upgradeFor, sourceAfterRendition } = await from("sources");
  const known = [...IMAGES, undefined];
  const levels = ["small", "medium", "large", "auto"];
  const kept = (zoom) => (zoom.kind === "fit" ? null : zoom.scale);
  return {
    siblings: siblings(await inEnglish(() => from("siblings")), await from("image-steps")),
    fits: IMAGES.flatMap((image) => STAGES.map((stage) => [image, stage, scaleOf(FIT, image, stage)])),
    zooms: SCALES.map((scale) => [
      scale,
      stepZoom(scale, "in").scale,
      stepZoom(scale, "out").scale,
      percent(scale),
    ]),
    saved: [null, 0, 0.05, 1.5, 16, 17].map((zoom) => [zoom, kept(savedZoom({ zoom }))]),
    fitted: levels.flatMap((level) =>
      STAGES.flatMap((stage) =>
        RATIOS.flatMap((ratio) =>
          known.map((source) => ({
            level,
            stage,
            ratio,
            source: source ?? null,
            edge: fittedSize({ level, isPhone: false }, stage, ratio, source),
          })),
        ),
      ),
    ),
    again: [300, 512, 513, 960, 1024, 1025, 4000].flatMap((wanted) =>
      EDGES.flatMap((edge) =>
        known.map((source) => ({
          wanted,
          edge,
          source: source ?? null,
          again: askAgain(wanted, { url: "u", edge, pixelSize: source }),
        })),
      ),
    ),
    needed: SCALES.flatMap((scale) =>
      RATIOS.flatMap((devicePixelRatio) =>
        known.map((source) => {
          const needed = neededEdge({ scale, fitted: undefined, devicePixelRatio, source });
          const rendition = size(1024, 768);
          const isTooSmall = upgradeFor({ needed, rendition, actual: false }) === "larger";
          return { scale, ratio: devicePixelRatio, source: source ?? null, needed, isTooSmall };
        }),
      ),
    ),
    after: EDGES.flatMap((edge) =>
      [size(1024, 768), size(500, 100)].flatMap((decoded) =>
        [undefined, size(4000, 3000)].map((source) => ({
          edge,
          decoded,
          source: source ?? null,
          after: sourceAfterRendition(source, decoded, edge) ?? null,
        })),
      ),
    ),
  };
}
