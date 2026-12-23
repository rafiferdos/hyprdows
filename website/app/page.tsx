import { ArrowUpRight, Download } from "lucide-react";
import Image from "next/image";
import { preload } from "react-dom";
import { Author } from "@/components/author";
import { Faq } from "@/components/faq";
import { Hero } from "@/components/hero";
import { ButtonLink } from "@/components/motion/button/base";
import { Overview } from "@/components/overview";
import { Picker } from "@/components/picker";
import { Sounds } from "@/components/sounds";
import { Workspaces } from "@/components/workspaces";
import { carousels, transitions } from "@/lib/presets";
import { AUTHOR, DESCRIPTION, DOWNLOAD, questions, REPO, SITE } from "@/lib/site";
import { cn } from "@/lib/utils";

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
      author: { "@type": "Person", name: AUTHOR.name, url: AUTHOR.portfolio, sameAs: AUTHOR.github, image: `${SITE}/author/teal.webp` },
      license: "https://opensource.org/license/mit",
      offers: { "@type": "Offer", price: 0, priceCurrency: "USD" },
    },
    { "@type": "FAQPage", mainEntity: questions.map((x) => ({ "@type": "Question", name: x.q, acceptedAnswer: { "@type": "Answer", text: x.a } })) },
  ],
};

const Key = ({ children }: { children: React.ReactNode }) => <kbd className="key">{children}</kbd>;

function Head({ title, children, className }: { title: string; children: React.ReactNode; className?: string }) {
  return (
    <div className={cn("relative z-20 mb-12 grid gap-6 md:mb-16 lg:grid-cols-[1.35fr_1fr] lg:items-end lg:gap-16", className)}>
      <h2 className="display text-[clamp(2.25rem,5.2vw,4.75rem)]">{title}</h2>
      <p className="max-w-[34rem] text-lg leading-relaxed text-muted-foreground">{children}</p>
    </div>
  );
}

const steps = [
  ["Download the setup file", "About 65 MB, with everything it needs inside."],
  ["Open it, then Next and Install", "Windows may say “Windows protected your PC”, because the file has no paid signature. Click More info, then Run anyway."],
  ["Choose your style", "Hyprland style joins all desktops into one place. Windows style keeps the taskbar and Task View as they are. Then press Win+2."],
];

export default function Page() {
  preload("/clips/hero.webp", { as: "image", fetchPriority: "high" });
  return (
    <>
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(data).replace(/</g, "\\u003c") }} />
      <a href="#carousels" className="sr-only z-50 rounded-full bg-foreground px-4 py-2 text-background focus:not-sr-only focus:fixed focus:top-4 focus:left-4">
        Skip to the content
      </a>

      <header className="absolute inset-x-0 top-0 z-20 bg-linear-to-b from-black/70 to-transparent pb-8">
        <div className="wrap-page flex items-center justify-between py-5">
          <span className="flex items-center gap-2.5 text-lg font-semibold tracking-tight">
            <Image src="/img/icon.png" alt="" width={28} height={28} /> Hyprdows
          </span>
          <div className="flex items-center gap-6">
            <a href={REPO} className="inline-flex min-h-10 items-center gap-1 font-medium underline-offset-4 hover:underline">
              GitHub <ArrowUpRight aria-hidden className="size-4" />
            </a>
            <a href="#author" className="inline-flex min-h-10 items-center gap-2.5 font-medium underline-offset-4 hover:underline">
              <Image src="/author/small.webp" alt="" width={36} height={36} unoptimized className="rounded-full" />
              <span className="max-sm:sr-only">{AUTHOR.name}</span>
            </a>
          </div>
        </div>
      </header>

      <main className="relative isolate">
        <Hero />

        <section id="carousels" className="violet scroll-mt-0 overflow-x-clip py-24 md:py-36">
          <div className="wrap-page">
            <Head title="Thirteen ways through your windows">
              Hold <Key>Alt</Key>, press <Key>Tab</Key>. Your windows come forward one by one, last used first, from every desktop. A quick tap still goes straight to the last one.
            </Head>
            <Picker items={carousels} prefix="car" label="Carousel" />
          </div>
        </section>

        <section id="overview" className="magenta overflow-x-clip pt-24 md:pt-36">
          <div className="wrap-page">
            <Head title="Every workspace at a glance" className="lg:mb-0">
              Windows shows the windows of one desktop at a time. Here they are all on one screen, where you left them.
            </Head>
            <Overview />
          </div>
        </section>

        <section id="desktops" className="orange overflow-x-clip py-24 md:py-36">
          <div className="wrap-page">
            <Head title="Win+3 goes to desktop 3">
              Windows 11 can only step to the next desktop. Hyprdows goes straight to the one you name, in one motion. Add <Key>Shift</Key> and the active window comes along.
            </Head>
            <Picker items={transitions} prefix="tr" label="Transition" sheet />
            <div className="mt-24 md:mt-36">
              <div className="mb-10 flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between lg:gap-16">
                <h3 className="text-3xl font-semibold tracking-tight md:text-4xl">Switches you can hear</h3>
                <p className="max-w-[34rem] text-lg leading-relaxed text-muted-foreground">Twelve packs in stereo, panned the way you travel. You hear a jump from desktop 1 to 3 here. In the app you can also turn sound off.</p>
              </div>
              <Sounds />
            </div>
          </div>
        </section>

        <section id="install" className="teal overflow-x-clip py-24 md:py-36">
          <div className="wrap-page grid gap-16 lg:grid-cols-[1.5fr_1fr] lg:items-center lg:gap-20">
            <div className="relative max-lg:order-2">
              <div aria-hidden className="lamp lamp-on -inset-x-[34%] -inset-y-[48%]" />
              <Image
                src="/img/app-setup.png"
                alt="The Hyprdows setup page: Windows style or Hyprland style, and a choice for each shortcut that is already taken"
                width={1164}
                height={791}
                sizes="(min-width: 1024px) 54rem, 92vw"
                className="h-auto w-full rounded-stage shadow-[0_40px_80px_-30px_#000,0_0_0_1px_color-mix(in_oklab,var(--light)_55%,transparent)]"
              />
            </div>
            <div>
              <h2 className="display text-[clamp(2.25rem,4.4vw,4rem)]">Installed in three steps</h2>
              <p className="mt-6 text-lg leading-relaxed text-muted-foreground">For Windows 11 24H2 or newer. No administrator rights, no account.</p>
              <ol className="mt-10 grid gap-8">
                {steps.map(([title, text], i) => (
                  <li key={title} className="grid grid-cols-[3rem_1fr] gap-4">
                    <span aria-hidden className="key self-start text-center text-xl font-semibold">
                      {i + 1}
                    </span>
                    <div>
                      <h3 className="text-lg font-semibold">{title}</h3>
                      <p className="mt-1 max-w-[34rem] leading-relaxed text-muted-foreground">{text}</p>
                    </div>
                  </li>
                ))}
              </ol>
              <div className="mt-10 flex flex-wrap items-center gap-x-6 gap-y-3">
                <ButtonLink href={DOWNLOAD} size="lg">
                  <Download aria-hidden className="size-4" /> Download
                </ButtonLink>
                <a href={`${REPO}/releases/latest`} className="inline-flex min-h-10 items-center font-medium text-tint underline decoration-1 underline-offset-4 hover:text-foreground">
                  Checksum and release notes
                </a>
              </div>
            </div>
          </div>
        </section>

        <section id="questions" className="plum relative overflow-x-clip py-24 md:py-36">
          <div aria-hidden className="lamp lamp-on -left-[25%] top-0 h-full w-[90%]" />
          <div className="wrap-page grid gap-10 lg:grid-cols-[1fr_1.7fr] lg:gap-20">
            <div>
              <h2 className="display text-[clamp(2.25rem,4.4vw,4rem)]">Good to know</h2>
              <p className="mt-6 max-w-[24rem] text-lg leading-relaxed text-muted-foreground">
                Anything else? The{" "}
                <a href={`${REPO}#all-features`} className="text-tint underline decoration-1 underline-offset-4 hover:text-foreground">
                  full feature list
                </a>{" "}
                and the{" "}
                <a href={`${REPO}#known-limits`} className="text-tint underline decoration-1 underline-offset-4 hover:text-foreground">
                  known limits
                </a>{" "}
                are on GitHub.
              </p>
            </div>
            <Faq />
          </div>
        </section>

        <Author />
      </main>

      <footer className="wrap-page flex flex-col gap-4 pt-10 pb-28 text-muted-foreground md:flex-row md:items-center md:justify-between">
        <p>MIT licence. This page sets no cookies.</p>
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
      </footer>

      <Workspaces />
    </>
  );
}
