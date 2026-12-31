<div align="center">

<img src="crates/app/assets/icon.svg" width="120" alt="مایکرۆفۆنێکی شین">

# Jirlee Lab

**بە کوردی قسە بکە، دەقەکە لەو شوێنە دەنووسرێت کە نیشاندەرەکەت لێیە.**

نووسین بە دەنگ بۆ Linux، بە سۆرانی، کورمانجی و ئینگلیزی. بچووک و خێرایە و بێ ئینتەرنێت کار دەکات.

[![Release](https://img.shields.io/github/v/release/Jirlee/jirlee-lab?style=flat-square&label=release&color=2f64e0)](https://github.com/Jirlee/jirlee-lab/releases/latest) [![Checks](https://img.shields.io/github/actions/workflow/status/Jirlee/jirlee-lab/ci-cd.yml?style=flat-square&branch=main&label=checks)](https://github.com/Jirlee/jirlee-lab/actions/workflows/ci-cd.yml) [![Docker Hub](https://img.shields.io/docker/v/jirleelingo/jirlee-lab?style=flat-square&sort=semver&label=docker&color=0b87ad)](https://hub.docker.com/r/jirleelingo/jirlee-lab) [![Licence](https://img.shields.io/badge/licence-GPL--3.0--or--later-0b87ad?style=flat-square)](LICENSE) [![Team Jirlee](https://img.shields.io/badge/made%20by-Team%20Jirlee-7442d6?style=flat-square)](https://jirlee.com)

**کوردی** · [Kurdî](README.kmr.md) · [English](README.md)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/demo-ckb-light.webp">
  <img src="docs/demo-ckb-dark.webp" width="720" alt="ڕستەیەک دەگوترێت، مایکرۆفۆنەکە سوور دەبێت و دەقەکە دەردەکەوێت، لەگەڵ دوگمەکانی کۆپی، PDF و دەق">
</picture>

[دابەزاندن](https://github.com/Jirlee/jirlee-lab/releases/latest) · [دامەزراندن](#دامەزراندن) · [یارمەتیمان بدە](#یارمەتیمان-بدە) · [jirlee.com](https://jirlee.com)

</div>

<div dir="rtl">

## چی دەکات

- **تایبەت بە خۆتە.** دەنگت هەرگیز لە کۆمپیوتەرەکەت دەرناچێت.
- **لە هەر شوێنێک بنووسە.** ‏Ctrlی ڕاست ڕابگرە و قسە بکە، یان جارێک لێی بدە بۆ دەستپێکردن و جارێکی تر بۆ کۆتایی.
- **تۆمارەکان بکە بە دەق.** فایلی دەنگ یان ڤیدیۆ ڕابکێشە ناو پەنجەرەکە. دەق، PDF، یان ژێرنووس بە SRT، VTT، LRC و JSON وەردەگریت.
- **دەقەکەت پاشەکەوت بکە.** بە یەک کلیک کۆپی بکە، یان وەک PDF یان فایلی دەق پاشەکەوتی بکە. لە فایلی PDFدا سۆرانی لە ڕاستەوە بۆ چەپە و دەتوانیت تێیدا بگەڕێیت.
- **ڕووکارەکەش بە سێ زمانە.** سۆرانی لە ڕاستەوە بۆ چەپ نیشان دەدرێت.
- **یەک جار ڕاستی بکەوە.** ناوێک کە بە هەڵە بیستراوە لە مێژوودا ڕاست بکەوە، لەوە بەدوا هەمیشە بەو شێوەیە دەینووسێت.
- **زمانەکە هەڵەیە؟** لە کاتی قسەکردندا لە پانێڵەکە کلیک لە ناوی زمانەکە بکە، هەموو قسەکانت بە زمانەکەی تر دەخوێنرێتەوە.
- **مایکرۆفۆنەکە بێدەنگە؟** بەرنامەکە خۆی پێت دەڵێت، و لە ڕێکخستنەکاندا دەتوانیت تاقی بکەیتەوە.
- **مێژوو.** لە دەقەکانی پێشوودا بگەڕێ، ئەستێرە لە گرنگەکان بدە، و ئەوەی بە هەڵە سڕیوتەتەوە بیگەڕێنەوە.
- **مێژووەکەت کۆدکراوە.** کلیلەکەی لە شوێنی وشە نهێنییەکانی سیستەمەکەتدایە. بە یەک دوگمە هەموو ئەوەی گوتووتە، لەگەڵ کلیلەکەی، دەیسڕیتەوە.
- **لە وێنەی شاشەدا نا.** لەسەر X11، کاتێک دوگمەی Print دادەگریت یان بەرنامەیەکی وێنەگرتنی شاشە دەکەیتەوە، وشەکانت دادەپۆشرێن. لەسەر Linux هیچ بەرنامەیەک ناتوانێت ڕێگە لە هەموو وێنەگرتنێک بگرێت، بۆیە دەتوانیت هەڵبژێریت کە هەرگیز پیشان نەدرێن.

## دامەزراندن

[دوایین وەشان](https://github.com/Jirlee/jirlee-lab/releases/latest) دابەزێنە. بۆ کۆمپیوتەری ٦٤ بیتە (x86-64). لەسەر Debian 12، Ubuntu 22.04 و نوێتر، فایلی <code dir="ltr">.deb</code> هەڵبژێرە:

</div>

```sh
sudo apt install ./jirlee-lab_*.deb
```

<div dir="rtl">

لە سیستەمەکانی تردا فایلی <code dir="ltr">.tar.gz</code> بکەرەوە و <code dir="ltr">./install.sh</code> بەکاربهێنە.

لە یەکەم کردنەوەدا زمانەکەت هەڵبژێرە و یەک جار مۆدێلەکەی دابەزێنە، تەنها یەک دوگمەیە. مۆدێلی کوردی ٤٢٫٦ مێگابایتە و سۆرانی و کورمانجی پێکەوەی تێدایە.

ئەگەر دەتەوێت خۆت دروستی بکەیت، سەیری [README.md](README.md#build-it-yourself) بکە.

## ئایا ئەمە وەشانی ڕەسەنە؟

‏Jirlee Lab تەنها لە [Releases](https://github.com/Jirlee/jirlee-lab/releases)ی ئەم پڕۆژەیە دابەزێنە. لەگەڵ هەر وەشانێکدا فایلێکی <code dir="ltr">.sha256</code> هەیە کە کۆدی هاشی پاکێجەکانی تێدایە. بیخە تەنیشت پاکێجەکە و ئەمە بنووسە:

</div>

```sh
sha256sum --check --ignore-missing jirlee-lab_*.sha256
```

<div dir="rtl">

‏`OK` واتە فایلەکە تەواوە و نەگۆڕاوە. GitHub هەر پاکێجێکیش واژۆ دەکات. بە [GitHub CLI](https://cli.github.com) دەزانیت کە پاکێجەکەت لێرە دروست کراوە:

</div>

```sh
gh attestation verify jirlee-lab_*.deb --repo Jirlee/jirlee-lab
```

<div dir="rtl">

## لە کام سیستەمدا کار دەکات

- ‏**X11:** بە تەواوی کار دەکات.
- ‏**GNOME 48 یان نوێتر و KDE Plasma لەسەر Wayland:** سیستەمەکە دوگمەیەکت لێ دەپرسێت و یەک جار مۆڵەت دەخوازێت.
- ‏**Sway، labwc و هاوشێوەکانیان:** فەرمانی <code dir="ltr">jirlee-lab toggle</code> بخە سەر دوگمەیەک. دەقەکە دەچێتە کلیپبۆرد.

> **تێبینی:** ‏GNOME و KDE لەسەر Wayland هێشتا لەسەر سیستەمی ڕاستەقینە تاقی نەکراونەتەوە. ئەگەر تاقیت کردەوە، [پێمان بڵێ](https://github.com/Jirlee/jirlee-lab/issues/new/choose).

## چەند وردە

لە سۆرانیدا نزیکەی یەک وشە لە سێ وشە پێویستی بە چاککردنەوە هەیە. لە کورمانجیدا نزیکەی یەک وشە لە یازدە وشە. ژمارەکان و وردەکارییەکان لە [README.md](README.md)دا هەن.

## یارمەتیمان بدە

ئەگەر دەقێکی کوردی هەڵەیە یان شتێک کار ناکات، [لێرە پێمان بڵێ](https://github.com/Jirlee/jirlee-lab/issues/new/choose). دەتوانیت بە کوردی بنووسیت.

## زیاتر لە Jirlee

- **[فەرهەنگی Jirlee](https://jirlee.com):** فەرهەنگ و وەرگێڕانی کوردی.
- **‏[Jirlee Pad](https://pad.jirlee.com):** پشکنینی ڕێنووس بۆ هەورامی.

## مۆڵەت

‏Jirlee Lab نەرمەکاڵایەکی ئازادە بە مۆڵەتی [GPL وەشانی ٣ یان نوێتر](LICENSE). بزوێنەری ناسینەوەی دەنگی [tinyasr](https://github.com/dkaraush/tinyasr) بەکاردەهێنێت کە Telegram سەرچاوەکەی کردووەتەوە. مۆڵەتەکان لە [NOTICE](NOTICE)دا هەن.

ئەم پرۆژەیە هیچ پەیوەندییەکی بە Telegramەوە نییە.

چاککردنەوەی دەقە کوردییەکان بە خۆشحاڵییەوە وەردەگیرێت.

</div>
