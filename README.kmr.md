<div align="center">

<img src="crates/app/assets/icon.svg" width="120" alt="Mîkrofoneke şîn">

# Jirlee Lab

**Bi kurdî biaxive, nivîs li cihê nîşanderê te tê nivîsandin.**

Nivîsandina bi deng ji bo Linuxê, bi kurmancî, soranî û îngilîzî. Biçûk û bilez e û bê înternet dixebite.

[![Release](https://img.shields.io/github/v/release/Jirlee/jirlee-lab?style=flat-square&label=release&color=2f64e0)](https://github.com/Jirlee/jirlee-lab/releases/latest) [![Checks](https://img.shields.io/github/actions/workflow/status/Jirlee/jirlee-lab/ci-cd.yml?style=flat-square&branch=main&label=checks)](https://github.com/Jirlee/jirlee-lab/actions/workflows/ci-cd.yml) [![Docker Hub](https://img.shields.io/docker/v/jirleelingo/jirlee-lab?style=flat-square&sort=semver&label=docker&color=0b87ad)](https://hub.docker.com/r/jirleelingo/jirlee-lab) [![Licence](https://img.shields.io/badge/licence-GPL--3.0--or--later-0b87ad?style=flat-square)](LICENSE) [![Team Jirlee](https://img.shields.io/badge/made%20by-Team%20Jirlee-7442d6?style=flat-square)](https://jirlee.com)

**Kurdî** · [English](README.md) · [کوردی](README.ckb.md)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/demo-kmr-light.webp">
  <img src="docs/demo-kmr-dark.webp" width="720" alt="Hevokek tê gotin, mîkrofon sor dibe û nivîs xuya dibe, bi bişkokên kopî, PDF û nivîsê">
</picture>

[Daxistin](https://github.com/Jirlee/jirlee-lab/releases/latest) · [Sazkirin](#sazkirin) · [Alîkariya me bike](#alîkariya-me-bike) · [jirlee.com](https://jirlee.com)

</div>

## Ew çi dike

- **Taybet dimîne.** Dengê te qet ji komputera te dernakeve.
- **Li her derê binivîse.** Ctrl ya rastê bigire û biaxive, an jî carekê lê bide ji bo destpêkê û carekê ji bo qedandinê.
- **Tomaran bike nivîs.** Pelên deng an vîdyoyê bikişîne nav pencereyê. Tu nivîsê, PDF an jêrnivîsan digirî: SRT, VTT, LRC û JSON.
- **Nivîsa xwe tomar bike.** Bi pêlekê wê kopî bike, an jî wekî PDF an pelê nivîsê tomar bike. Di PDFê de tu dikarî li peyvan bigerî.
- **Rûkar jî bi sê zimanan e.**
- **Carekê rast bike.** Navekî ku şaş hatiye bihîstin di dîrokê de rast bike, ji wê û pê ve her tim wisa tê nivîsandin.
- **Ziman şaş e?** Dema ku diaxivî, li panelê pêl navê zimên bike: her tiştê ku te gotiye bi zimanê din tê xwendin.
- **Mîkrofon bêdeng e?** Bername bixwe ji te re dibêje, û di mîhengan de tu dikarî wê biceribînî.
- **Dîrok.** Di nivîsên berê de bigere, stêrkê bide yên girîng, û ya ku te bi şaşî jêbiriye vegerîne.
- **Dîroka te şîfrekirî ye.** Mifte di cihê şîfreyan ê sîstema te de ye. Bi bişkokekê tu dikarî her tiştê ku te gotiye, bi mifteyê re, jê bibî.
- **Ne di wêneyên ekranê de.** Li ser X11, dema ku tu pêl bişkoka Print bikî an bernameyeke wêneyên ekranê vekî, peyvên te tên nixumandin. Li ser Linuxê tu bername nikare rê li her wêneyê bigire, lewma tu dikarî hilbijêrî ku ew qet neyên nîşandan.

## Sazkirin

[Weşana dawî](https://github.com/Jirlee/jirlee-lab/releases/latest) daxîne. Ew ji bo komputerên 64-bit (x86-64) e. Li ser Debian 12, Ubuntu 22.04 û nûtir pelê `.deb` hilbijêre:

```sh
sudo apt install ./jirlee-lab_*.deb
```

Li ser sîstemên din pelê `.tar.gz` veke û `./install.sh` bixebitîne.

Di vekirina yekem de zimanê xwe hilbijêre û modela wî carekê daxîne, tenê bişkokek heye. Modela kurdî 42,6 MB ye û kurmancî û soranî bi hev re tê de ne.

Eger tu dixwazî bi xwe ava bikî, li [README.md](README.md#build-it-yourself) binêre.

## Gelo ev guhertoya resen e?

Jirlee Lab tenê ji [Releases](https://github.com/Jirlee/jirlee-lab/releases) a vê projeyê daxîne. Bi her weşanê re pelekî `.sha256` heye ku kodên hash ên paketan tê de ne. Wî deyne cem paketê û vê binivîse:

```sh
sha256sum --check --ignore-missing jirlee-lab_*.sha256
```

`OK` tê wateya ku pel temam e û nehatiye guhertin. GitHub her paketê îmze jî dike. Bi [GitHub CLI](https://cli.github.com) tu dizanî ku paketa te li vir hatiye çêkirin:

```sh
gh attestation verify jirlee-lab_*.deb --repo Jirlee/jirlee-lab
```

## Li ser kîjan sîstemê dixebite

- **X11:** bi temamî dixebite.
- **GNOME 48 an nûtir û KDE Plasma li ser Wayland:** sîstem ji te bişkokekê dipirse û carekê destûrê dixwaze.
- **Sway, labwc û yên wekî wan:** fermana `jirlee-lab toggle` bi bişkokekê ve girê bide. Nivîs diçe panoyê.

> [!NOTE]
> GNOME û KDE li ser Wayland hîn li ser sîstemên rastîn nehatine ceribandin. Eger tu biceribînî, [ji me re bibêje](https://github.com/Jirlee/jirlee-lab/issues/new/choose).

## Çiqas rast e

Di kurmancî de nêzîkî yek ji yazdeh peyvan divê were rastkirin, di soranî de nêzîkî yek ji sê peyvan. Hejmar û hûrgilî di [README.md](README.md) de ne.

## Alîkariya me bike

Eger nivîseke kurdî şaş be an tiştek nexebite, [li vir ji me re bibêje](https://github.com/Jirlee/jirlee-lab/issues/new/choose). Tu dikarî bi kurdî binivîsî.

## Zêdetir ji Jirlee

- **[Ferhenga Jirlee](https://jirlee.com):** ferheng û wergera kurdî.
- **[Jirlee Pad](https://pad.jirlee.com):** rastnivîs ji bo hewramî.

## Destûrname

Jirlee Lab nermalava azad e, bi destûrnameya [GPL 3 an nûtir](LICENSE). Ew motora [tinyasr](https://github.com/dkaraush/tinyasr) bi kar tîne, ya ku Telegramê çavkaniya wê vekiriye. Destûrname di [NOTICE](NOTICE) de ne.

Têkiliya vê projeyê bi Telegramê re tune.

Rastkirina nivîsên kurdî bi kêfxweşî tê qebûlkirin.
