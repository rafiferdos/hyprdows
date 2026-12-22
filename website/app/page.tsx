import { ArrowUpRight, Download } from "lucide-react";
import Image from "next/image";
import { preload } from "react-dom";
import { Clip, Stage } from "@/components/clip";
import { Faq } from "@/components/faq";
import { ButtonLink } from "@/components/motion/button/base";
import { ScrollReveal } from "@/components/motion/scroll-reveal";
import { Picker } from "@/components/picker";
import { Sounds } from "@/components/sounds";
import { Workspaces } from "@/components/workspaces";
import { carousels, transitions } from "@/lib/presets";
import { DESCRIPTION, DOWNLOAD, questions, REPO, SITE } from "@/lib/site";

const data = {
  "@context": "https://schema.org",
  "@graph": [
    {
      "@type": "SoftwareApplication",
      name: "Hyprdows",
      description: DESCRIPTION,
      url: SITE,
      image: `${SITE}/opengraph-image.png`,
      applicationCategory: "UtilitiesApplication",
      operatingSystem: "Windows 11",
      downloadUrl: DOWNLOAD,
      sameAs: REPO,
      license: "https://opensource.org/license/mit",
      offers: { "@type": "Offer", price: 0, priceCurrency: "USD" },
    },
    { "@type": "FAQPage", mainEntity: questions.map((x) => ({ "@type": "Question", name: x.q, acceptedAnswer: { "@type": "Answer", text: x.a } })) },
  ],
};

function Head({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <ScrollReveal className="mb-10 max-w-2xl md:mb-14">
      <h2 className="text-4xl leading-[1.08] font-medium tracking-[-0.03em] md:text-5xl">{title}</h2>
      <p className="mt-5 text-lg leading-relaxed text-muted-foreground">{children}</p>
    </ScrollReveal>
  );
}

const Key = ({ children }: { children: React.ReactNode }) => <kbd className="key text-foreground">{children}</kbd>;

export default function Page() {
  preload("/clips/hero.webp", { as: "image", fetchPriority: "high" });
  return (
    <>
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(data).replace(/</g, "\\u003c") }} />
      <a href="#carousels" className="sr-only z-50 rounded-full bg-foreground px-4 py-2 text-background focus:not-sr-only focus:fixed focus:top-4 focus:left-4">
        Skip to the content
      </a>

      <header className="wrap-page flex items-center justify-between py-5">
        <span className="flex items-center gap-2.5 text-lg font-semibold tracking-tight">
          <Image src="/img/icon.png" alt="" width={28} height={28} /> Hyprdows
        </span>
        <a href={REPO} className="inline-flex min-h-10 items-center gap-1 font-medium underline-offset-4 hover:underline">
          GitHub <ArrowUpRight aria-hidden className="size-4" />
        </a>
      </header>

      <main>
        <section id="top" className="wrap-page pt-10 pb-24 md:pt-16 md:pb-36">
          <h1 className="text-[14vw] leading-[1.14] font-medium tracking-[-0.045em] sm:text-[min(7.8vw,6rem)]">
            <span className="whitespace-nowrap">
              <kbd className="key">Alt</kbd>
              <span className="mx-[0.12em] text-muted-foreground">+</span>
              <kbd className="key">Tab</kbd>,
            </span>{" "}
            <span className="whitespace-nowrap">but beautiful.</span>
          </h1>
          <div className="mt-8 mb-12 flex flex-col gap-8 md:mt-10 md:mb-16 lg:flex-row lg:items-end lg:justify-between">
            <p className="max-w-xl text-lg leading-relaxed text-muted-foreground md:text-xl md:leading-relaxed">
              Your windows come to the front in 3D, any desktop is one key away, and every workspace fits on one screen. Free and open source, for Windows 11.
            </p>
            <div className="flex shrink-0 flex-wrap gap-3">
              <ButtonLink href={DOWNLOAD} size="lg">
                <Download aria-hidden className="size-4" /> Download
              </ButtonLink>
              <ButtonLink href={REPO} size="lg" variant="outline">
                View on GitHub
              </ButtonLink>
            </div>
          </div>
          <Stage>
            <Clip name="hero" label="Pressing Alt+Tab with Hyprdows: open windows circle a planet, spiral out of a black hole, climb a helix and fan out like a hand of cards" />
          </Stage>
        </section>

        <section id="carousels" className="scroll-mt-10 border-t py-24 md:py-36">
          <div className="wrap-page">
            <Head title="Thirteen ways through your windows">
              Hold <Key>Alt</Key>, press <Key>Tab</Key>. Your windows come forward one by one, last used first, from every desktop. A quick tap still goes straight to the last one.
            </Head>
            <Picker items={carousels} first="helix" prefix="car" label="Carousel" />
          </div>
        </section>

        <section id="overview" className="scroll-mt-10 border-t py-24 md:py-36">
          <div className="wrap-page">
            <Head title="Every workspace at a glance">Windows shows the windows of one desktop at a time. Here they are all on one screen, where you left them.</Head>
            <div className="grid gap-16 md:gap-28">
              <figure className="grid items-center gap-8 lg:grid-cols-[1.9fr_1fr] lg:gap-14">
                <Stage>
                  <Clip name="ov-zoom" still label="The desktop shrinks into the middle of the screen while four other workspaces appear around it" />
                </Stage>
                <figcaption>
                  <h3 className="text-2xl font-medium tracking-tight">
                    <Key>Win</Key> <Key>Tab</Key>
                  </h3>
                  <p className="mt-4 text-lg leading-relaxed text-muted-foreground">Your desktop steps back and the others appear around it, their windows still moving.</p>
                </figcaption>
              </figure>
              <figure className="grid items-center gap-8 lg:grid-cols-[1fr_1.9fr] lg:gap-14">
                <Stage className="lg:order-2">
                  <Clip name="ov-ring" still label="Flying into a workspace: its windows leave their places, form a ring that turns and zooms, and fly back out" />
                </Stage>
                <figcaption>
                  <h3 className="text-2xl font-medium tracking-tight">
                    <Key>Win</Key> <Key>Tab</Key> <Key>Tab</Key>
                  </h3>
                  <p className="mt-4 text-lg leading-relaxed text-muted-foreground">Fly into the active one. Its windows leave their places and form your carousel. The mouse wheel zooms, all the way in or back out.</p>
                </figcaption>
              </figure>
              <div className="grid gap-10 md:grid-cols-2">
                <figure>
                  <Image
                    src="/img/overview-search.png"
                    alt="Typing mail in the overview brings up the workspace with the mail window"
                    width={1280}
                    height={720}
                    sizes="(min-width: 768px) 38rem, 92vw"
                    className="h-auto rounded-stage"
                  />
                  <figcaption className="mt-4 text-lg text-muted-foreground">Start typing to find a window on any desktop.</figcaption>
                </figure>
                <figure>
                  <Image
                    src="/img/overview-grid.png"
                    alt="The overview as a grid in the light theme, a window is being dragged from workspace 1 to workspace 3"
                    width={1280}
                    height={720}
                    sizes="(min-width: 768px) 38rem, 92vw"
                    className="h-auto rounded-stage"
                  />
                  <figcaption className="mt-4 text-lg text-muted-foreground">Drag a window to the workspace where it belongs.</figcaption>
                </figure>
              </div>
            </div>
          </div>
        </section>

        <section id="desktops" className="scroll-mt-10 border-t py-24 md:py-36">
          <div className="wrap-page">
            <Head title="Win+3 goes to desktop 3">
              Windows 11 can only step to the next desktop. Hyprdows goes straight to the one you name, in one motion. Add <Key>Shift</Key> and the active window comes along.
            </Head>
            <Picker items={transitions} first="glide" prefix="tr" label="Transition" still />
            <div className="mt-24 md:mt-32">
              <h3 className="text-2xl font-medium tracking-tight md:text-3xl">Switches you can hear</h3>
              <p className="mt-3 mb-8 max-w-xl text-lg leading-relaxed text-muted-foreground">Twelve packs in stereo, panned the way you travel. You hear a jump from desktop 1 to 3 here. In the app you can also turn sound off.</p>
              <Sounds />
            </div>
          </div>
        </section>

        <section id="install" className="scroll-mt-10 border-t py-24 md:py-36">
          <div className="wrap-page grid gap-14 lg:grid-cols-[1fr_1.15fr] lg:gap-20">
            <div>
              <Head title="Installed in three steps">For Windows 11 24H2 or newer. No administrator rights, no account.</Head>
              <ol className="grid gap-8">
                {[
                  ["Download the setup file", "About 65 MB, with everything it needs inside."],
                  ["Open it, then Next and Install", "Windows may say “Windows protected your PC”, because the file has no paid signature. Click More info, then Run anyway."],
                  ["Choose your style", "Hyprland style joins all desktops into one place. Windows style keeps the taskbar and Task View as they are. Then press Win+2."],
                ].map(([title, text], i) => (
                  <li key={title} className="grid grid-cols-[2.5rem_1fr] gap-4">
                    <span aria-hidden className="key self-start text-center text-lg font-medium text-teal">
                      {i + 1}
                    </span>
                    <div>
                      <h3 className="text-lg font-semibold">{title}</h3>
                      <p className="mt-1 leading-relaxed text-muted-foreground">{text}</p>
                    </div>
                  </li>
                ))}
              </ol>
              <div className="mt-10 flex flex-wrap items-center gap-x-6 gap-y-3">
                <ButtonLink href={DOWNLOAD} size="lg">
                  <Download aria-hidden className="size-4" /> Download
                </ButtonLink>
                <a href={`${REPO}/releases/latest`} className="inline-flex min-h-10 items-center font-medium text-teal underline underline-offset-4">
                  Checksum and release notes
                </a>
              </div>
            </div>
            <Image
              src="/img/app-setup.png"
              alt="The Hyprdows setup page: Windows style or Hyprland style, and a choice for each shortcut that is already taken"
              width={1164}
              height={791}
              sizes="(min-width: 1024px) 40rem, 92vw"
              className="h-auto w-full self-center rounded-stage border"
            />
          </div>
        </section>

        <section id="questions" className="scroll-mt-10 border-t py-24 md:py-36">
          <div className="wrap-page grid gap-4 lg:grid-cols-[1fr_1.9fr] lg:gap-14">
            <Head title="Good to know">
              Anything else? The{" "}
              <a href={`${REPO}#all-features`} className="text-teal underline underline-offset-4">
                full feature list
              </a>{" "}
              and the{" "}
              <a href={`${REPO}#known-limits`} className="text-teal underline underline-offset-4">
                known limits
              </a>{" "}
              are on GitHub.
            </Head>
            <Faq />
          </div>
        </section>
      </main>

      <footer className="border-t">
        <div className="wrap-page flex flex-col gap-4 pt-10 pb-28 text-muted-foreground md:flex-row md:items-center md:justify-between">
          <p>
            Made by{" "}
            <a href="https://github.com/rafiferdos" className="text-foreground underline underline-offset-4">
              rafiferdos
            </a>
            . MIT licence. This page sets no cookies.
          </p>
          <ul className="flex flex-wrap gap-x-6">
            {[
              ["Source code", REPO],
              ["What’s new", `${REPO}/blob/main/CHANGELOG.md`],
              ["Report a problem", `${REPO}/issues`],
            ].map(([name, href]) => (
              <li key={name}>
                <a href={href} className="inline-flex min-h-10 items-center underline-offset-4 hover:text-foreground hover:underline">
                  {name}
                </a>
              </li>
            ))}
          </ul>
        </div>
      </footer>

      <Workspaces />
    </>
  );
}
