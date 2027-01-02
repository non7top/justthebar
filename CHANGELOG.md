# Changelog

## [0.12.0](https://github.com/non7top/justthebar/compare/v0.11.0...v0.12.0) (2027-01-02)


### Features

* **intro:** pace panel row cascade with delay and bottom rebounce ([da05e45](https://github.com/non7top/justthebar/commit/da05e45fe868caa79df002a3a68a71490316cfc7))


### Bug Fixes

* **anim:** chain tiled transitions and clip expanding panel contents ([dafab95](https://github.com/non7top/justthebar/commit/dafab955c0651991a8c8bf1ff58792bae0f3db8c))
* **anim:** chain tiled transitions, clip panels, and skip non-emoji layers ([01e50f1](https://github.com/non7top/justthebar/commit/01e50f1acc27b0afd50af32051fab1b8a741e452))
* **intro:** clamp bounce only against lower widgets and tune cascade ([6feb9ef](https://github.com/non7top/justthebar/commit/6feb9efa9af721bd1f193d5b8f82da723771b48d))
* **widgets:** offload system polls and skip idle clock redraws ([0232a46](https://github.com/non7top/justthebar/commit/0232a46ca865342cf0f3c9c8d87f2f62a6b492f2))
* **widgets:** offload system polls and skip idle clock redraws ([a380f2f](https://github.com/non7top/justthebar/commit/a380f2fa79f1395178ca5216a55949d033161d8f))


### Performance Improvements

* **bar:** cache layout, throttle pointer glow, and fix tile hot_track ([8d01236](https://github.com/non7top/justthebar/commit/8d0123612b9b01ba8d4ef632c9b2f1daf99702ca))
* **ui:** disjoint damage, Direct2D resource cache, and bar layout cache ([609d793](https://github.com/non7top/justthebar/commit/609d79392380b2d432415729c2699fbc81f39d77))
* **ui:** keep disjoint damage rects and cache Direct2D resources ([d7162f9](https://github.com/non7top/justthebar/commit/d7162f99597f859c66e6e73727399d638b0161e1))
* **ui:** skip offscreen layers for non-emoji faded labels ([20cae55](https://github.com/non7top/justthebar/commit/20cae55ff6909435e017ebe68c4ce96169424ba5))

## [0.11.0](https://github.com/non7top/justthebar/compare/v0.10.0...v0.11.0) (2027-01-02)


### Features

* add a C ABI for widget plugins ([a314ab0](https://github.com/non7top/justthebar/commit/a314ab0e08690d4e72e3b41d0364be7e9f58b8f2))
* add a C ABI for widget plugins ([307380e](https://github.com/non7top/justthebar/commit/307380ef0e3c8ff78ffff14ae43d6e3eb003aed1))
* **effects:** add effect plugins and a breathing glow for group titles ([2603a55](https://github.com/non7top/justthebar/commit/2603a55d71ae32dd39e631355a7481010071e3f0))
* **effects:** add effect plugins and a breathing glow for group titles ([a29df84](https://github.com/non7top/justthebar/commit/a29df84ce6d693d2c0a3fde211e83b0696248194))
* give widget plugins middle and right clicks, the wheel and hover ([d88c119](https://github.com/non7top/justthebar/commit/d88c119a108d7be1ff28beaadec5ee1843a29e63))
* **media:** show the icon of the app that plays ([d20bd6d](https://github.com/non7top/justthebar/commit/d20bd6df1e91d90f356eb70c84b41d8477aa16b1))
* **media:** show the icon of the app that plays ([00b9994](https://github.com/non7top/justthebar/commit/00b9994660a4f0c2cf181aa20de82d4b6181b734))
* **tasks:** head a tiled group with its header tile ([cd2c29f](https://github.com/non7top/justthebar/commit/cd2c29fd6bc01d71811d66eacab145e387059a57))
* **tasks:** set tiling per group and mark group titles ([645838d](https://github.com/non7top/justthebar/commit/645838d71cc31dea064b7f7ee19cab23621e72bb))
* **tasks:** turn crowded groups into rows of square tiles ([8cabcc1](https://github.com/non7top/justthebar/commit/8cabcc1ab99b571946dc62a69f45aa62394e9cd9))
* **tasks:** turn crowded groups into rows of square tiles ([61b2a92](https://github.com/non7top/justthebar/commit/61b2a92c3fd3bf0978d5807bcfb6057522a312e3))
* **themes:** add glossy, flat and win7 themes and CSS theme files ([8009633](https://github.com/non7top/justthebar/commit/8009633a610fb3f6a02dfe10bd3ea4ca9ae61867))
* **themes:** built-in glossy, flat and win7 themes and CSS theme files ([18b3cd6](https://github.com/non7top/justthebar/commit/18b3cd6d503b5e0b6cccad4859242e7a7f9f0e63))
* **vpn:** show Throne's Tun in blue and put the endpoint arrow under the icon ([c4843cd](https://github.com/non7top/justthebar/commit/c4843cdb41584d6f9f1c23025a3f3cb0b7beec7d))
* **vpn:** show Throne's Tun in blue and put the endpoint arrow under the icon ([1fb99a6](https://github.com/non7top/justthebar/commit/1fb99a6ec01e571842cb65a2b5855d6205831286))
* **weather:** feels-like as the main temperature, moving hourly icons, town in the compact widget ([651d496](https://github.com/non7top/justthebar/commit/651d4968a730e16ba2943366fa5acc9d2f5b4cbf))
* **weather:** fly the panel as a flag instead of growing a column ([9469d9f](https://github.com/non7top/justthebar/commit/9469d9f42568f2c5b203d8f6135252527150ab6d))
* **weather:** grow the panel as a column beside other widgets ([6c7ad10](https://github.com/non7top/justthebar/commit/6c7ad10a29779a2f5eaaddd00a4ff63da113f584))
* **weather:** locate with ipinfo and mark a town far from the IP address ([48a5e65](https://github.com/non7top/justthebar/commit/48a5e65614d0aeb6956ffc390160007a18847f76))
* **weather:** locate with ipinfo and mark a town far from the IP address ([126b66b](https://github.com/non7top/justthebar/commit/126b66ba727723a32a9de6185ddf3c39a5cd6133))
* **weather:** move the hourly icons while the pointer is on the widget ([d7e8dea](https://github.com/non7top/justthebar/commit/d7e8dea667dbc005f3db5ea19da23a51819f6de4))
* **weather:** name the town in the compact widget ([99951a0](https://github.com/non7top/justthebar/commit/99951a094d19bc3448d887fe00d0ec9577274e5d))
* **weather:** show the feels-like temperature as the main one ([8feb6a2](https://github.com/non7top/justthebar/commit/8feb6a287121422d3b27c62bda0c478503a02445))
* **widgets:** expand the memory and AI usage widgets on middle click ([9ec9014](https://github.com/non7top/justthebar/commit/9ec9014871cea678a65b0f58256d055550cfb052))
* **widgets:** expand weather, memory and AI usage as flags ([fc57bff](https://github.com/non7top/justthebar/commit/fc57bff074fb4aaa1fcb3aa140f7008cf8ee483d))
* **widgets:** ripple a widget panel open and closed ([606f376](https://github.com/non7top/justthebar/commit/606f376f07da5edd5560cd8b04f4b21ee02d78cd))
* **widgets:** ripple a widget panel open and closed ([79bd68b](https://github.com/non7top/justthebar/commit/79bd68b039e6a788b806e33712294fd805b5ec7a))


### Bug Fixes

* **tasks:** fade the themed face with its button in the ripple ([6291ffa](https://github.com/non7top/justthebar/commit/6291ffa7cef958242f2f0073ab487c7a06daafdf))
* **tasks:** fold a group on the clicked bar only ([1cf5ce6](https://github.com/non7top/justthebar/commit/1cf5ce6d0bed3879fd67371bb4aaae320557ed05))
* **tasks:** fold a group on the clicked bar only ([410a393](https://github.com/non7top/justthebar/commit/410a393d55d60aab9b9fa5ed64caee9b7c221584))
* **tasks:** fold a line of tiles as one item ([1c7a74a](https://github.com/non7top/justthebar/commit/1c7a74a2e4aaecfcabeb8a3393ed19978d4d3a1e))
* **tasks:** fold lines of tiles one after another ([378246b](https://github.com/non7top/justthebar/commit/378246b42741a0eab937c2b1ebd4890c2aaea2b9))
* **tasks:** keep tiles in place while a group folds or unfolds ([71445e5](https://github.com/non7top/justthebar/commit/71445e51ee7eb31a0fad2c4b94e58ba2d361f8c3))
* **tasks:** narrow the space between tiles ([4de4a99](https://github.com/non7top/justthebar/commit/4de4a996b514791bbdda7ef3f14bd4f2eb4cfe96))
* **tasks:** share tiles equally between lines and stretch them ([d679338](https://github.com/non7top/justthebar/commit/d67933892c3d20560fec36431a39793824b852ee))
* **tasks:** slide the close button in while the pointer moves ([a1b5bc9](https://github.com/non7top/justthebar/commit/a1b5bc95da53c018cb2d774d1462de19c5a2b079))
* **themes:** change the theme without recreating the bars and pick it from a menu ([361045d](https://github.com/non7top/justthebar/commit/361045d81c692bdaf3fed774a28a3fc03fb167fd))
* **themes:** show hover on the win7 theme and on windows with hidden icons ([bb1f463](https://github.com/non7top/justthebar/commit/bb1f463a0a1adc32c7fd1cd5fa650807ec959bba))
* **themes:** space the win7 tiles further apart and soften their inner line ([72d2d7f](https://github.com/non7top/justthebar/commit/72d2d7fd44e02692bc85e32e3e6130e58a0d018a))
* **themes:** theme widget faces as well as task buttons ([75b8dbc](https://github.com/non7top/justthebar/commit/75b8dbce581a38b44535ccaa09d316465c8101d5))
* **widgets:** keep the bars when a panel is expanded or collapsed ([44a5986](https://github.com/non7top/justthebar/commit/44a5986faaafda06b9653de1faa28272b5d59fc7))
* **widgets:** open and close a widget on its own bar only ([a0ea80d](https://github.com/non7top/justthebar/commit/a0ea80d7a194fcb97c7eddba0ec8ef2ad0bf0362))
* **widgets:** open and close a widget on its own bar only ([eb5a8b7](https://github.com/non7top/justthebar/commit/eb5a8b73d3ad84e6e26d82effdf6566d3c918308))
* **widgets:** shrink a wide icon to its narrow cell ([8537c69](https://github.com/non7top/justthebar/commit/8537c69eb0381a5187cb7351535bdaeae13809e1))


### Performance Improvements

* **render:** redraw only the part of a bar that changed ([5b034df](https://github.com/non7top/justthebar/commit/5b034dffdefd12ec80e12ec68274b59caef13b50))
* **render:** redraw only the part of a bar that changed ([838fc62](https://github.com/non7top/justthebar/commit/838fc62c850a41e14c3229bba5e80f1297699f89))

## [0.10.0](https://github.com/non7top/justthebar/compare/v0.9.0...v0.10.0) (2026-12-30)


### Features

* add appearance.buttons to choose the earlier flat task buttons ([fba8a70](https://github.com/non7top/justthebar/commit/fba8a709c9787232d037e135be3c9e8c768eb7e7))
* add appearance.glass to ask for the system blur that DWMBlurGlass draws ([363083c](https://github.com/non7top/justthebar/commit/363083c899f277098c5c64b4b47da66fd6a89a55))
* add appearance.glass to ask for the system blur that DWMBlurGlass draws ([475948a](https://github.com/non7top/justthebar/commit/475948a877c46d4c5b1dbb10642e84ecc35c3699))
* **app:** fold and unfold several groups at once ([f6eb939](https://github.com/non7top/justthebar/commit/f6eb939888493cb2f08922ec0425002642e2d320))
* **app:** frame the previews like the panel, delay their closing and use two columns for many ([71b0bf4](https://github.com/non7top/justthebar/commit/71b0bf459778044d4055272c7c729b1a86433819))
* **app:** frame the window previews like the panel and use two columns for many ([92a7a22](https://github.com/non7top/justthebar/commit/92a7a2226261906fe0da29496f3663d4b1fea6ea))
* **app:** let a group show each window's own icon ([baabf17](https://github.com/non7top/justthebar/commit/baabf17cdbf4178e94f5a4240355051bf67a08ef))
* **app:** let a group show each window's own icon ([ad4651e](https://github.com/non7top/justthebar/commit/ad4651e9c11051c9e44fd6d8352d8c2471add4bf))
* **app:** let what follows a folding group lag, bump and bounce back ([d5b9d03](https://github.com/non7top/justthebar/commit/d5b9d03ac5c71f8451ad1129da617402a494db55))
* **app:** log what SETPOS answers and what is in front when the taskbar shows ([7e6f65c](https://github.com/non7top/justthebar/commit/7e6f65c25c69b40a30b07350021ed18d922079b7))
* **app:** ripple a group's buttons as it folds and unfolds ([ded0a9f](https://github.com/non7top/justthebar/commit/ded0a9f9523a8b8ce1c8a455cb35878a3eafe701))
* **app:** ripple a group's buttons as it folds and unfolds ([a46f461](https://github.com/non7top/justthebar/commit/a46f46198de22bd3fa689a45ae569b52dcfcea3a))
* **app:** show live window previews when hovering a task button ([002a2f6](https://github.com/non7top/justthebar/commit/002a2f6a8994b00f07b26674fbed34f9405ab59c))
* **app:** show live window previews when hovering a task button ([a52d6c8](https://github.com/non7top/justthebar/commit/a52d6c8cbc94851de487579b712bcf24bff37d73))
* **branding:** name the app PryBar and give it an icon ([05dc156](https://github.com/non7top/justthebar/commit/05dc15667b71e9ce4df12dd58b6a49db7e0103e5))
* **branding:** name the app PryBar and give the app and installer an icon ([dc140f3](https://github.com/non7top/justthebar/commit/dc140f33af61c46ca50eef32eca17501f39d78a6))
* **calendar:** lay out, hit-test and draw a month calendar ([611f10c](https://github.com/non7top/justthebar/commit/611f10ce93689bd576d2a6c69b1ea7040831e35f))
* **calendar:** remake the flyout in the Windows Aero style ([e3ced71](https://github.com/non7top/justthebar/commit/e3ced71b8a506cc60416e1d4e0d3222277ad171d))
* draw no button for a pin with nothing open ([585ba15](https://github.com/non7top/justthebar/commit/585ba150cb66d8aff2ab250c3715a2ab128c9dbb))
* draw no button for a pin with nothing open ([67a7798](https://github.com/non7top/justthebar/commit/67a77986997600a842e9031530eb44c9396020ba))
* name the program files prybar ([c31da5c](https://github.com/non7top/justthebar/commit/c31da5c4a9e239f53037ea4f56368ef73ac63f43))
* name the program files prybar, taking over the old settings ([d9682d6](https://github.com/non7top/justthebar/commit/d9682d6ab9bfc3286e61d9b8b80db246ec96869a))
* **pins:** keep a pin on the bar it was dropped on ([0a5fa69](https://github.com/non7top/justthebar/commit/0a5fa69179d2084cb5ed9f0a8d3cfb19dbcf12fd))
* **pins:** keep a pin on the bar it was dropped on ([52c8f37](https://github.com/non7top/justthebar/commit/52c8f37cbba058aa28421a946fc1f6952c3fe91b))
* **preview:** draw glass previews through composition, as the bars are ([a9a0c73](https://github.com/non7top/justthebar/commit/a9a0c7387192cfeaff6d93ca0089e0216b466aea))
* **preview:** draw glass previews through composition, as the bars are ([db07cc5](https://github.com/non7top/justthebar/commit/db07cc5eee61a5b34b240cb47718bf6ef5483345))
* **scene:** draw panes clipped to their rectangles ([63170bc](https://github.com/non7top/justthebar/commit/63170bc70e4cbe7882e476463980fdb6501e2699))
* **scene:** outline rounded rectangles ([2d91b96](https://github.com/non7top/justthebar/commit/2d91b9666118d62e20d2bee25453c44e6daa8191))
* **ui:** add an aero glass option with blur behind the bar ([dba241b](https://github.com/non7top/justthebar/commit/dba241bec2425d0a652d91b0dfb298bfd3126e7f))
* **ui:** add an aero glass option with blur behind the bar ([6226b35](https://github.com/non7top/justthebar/commit/6226b35e2f119d4345f00c75c7a043b6d24ba719))
* **ui:** light the hovered task button like Windows 7 ([e9692bf](https://github.com/non7top/justthebar/commit/e9692bf3baeb4cd7f12b70dbdd852066e1eabf2d))
* **ui:** make aero clear glass so that text behind the bar stays readable ([faaabd9](https://github.com/non7top/justthebar/commit/faaabd9eb9037ecbdbbfbc93692f6da90714e3e2))
* **ui:** raise the task buttons with a bevel and set them closer together ([c86c125](https://github.com/non7top/justthebar/commit/c86c125fd176abab3d6dbce79a5355b0512a6c47))
* **ui:** raise the task buttons with a bevel and set them closer together ([2cc987d](https://github.com/non7top/justthebar/commit/2cc987dcee3e8ec90bc631f7f1746f55ef9a1078))
* **ui:** remove the lens effects from the 3d renderer ([f0c2123](https://github.com/non7top/justthebar/commit/f0c2123c21512e6e8105125e6080492ddf573028))
* **ui:** replace the 3d lens effects with rounded buttons and a Win7 hover ([7eb3e96](https://github.com/non7top/justthebar/commit/7eb3e96fc99b4496c549137078bca5b8b14d15db))
* **ui:** ripple the buttons in from the Start orb when the app starts ([2761bc2](https://github.com/non7top/justthebar/commit/2761bc2f66c81610598688f7eeae25c4e15f7ce3))
* **ui:** ripple the buttons in when the app starts ([36ab821](https://github.com/non7top/justthebar/commit/36ab8219cfe916b44e2f40a0693ddfd23be25682))
* **ui:** round the corners of task buttons ([075c580](https://github.com/non7top/justthebar/commit/075c580a31da5b0530b657d5b00aaecc011c9bfb))
* **ui:** run the start-up ripple down the bar once more ([3e51115](https://github.com/non7top/justthebar/commit/3e5111576b15912a34ecc434eaa162b3eed48174))
* **ui:** shadow the text and outline the buttons on glass ([f2f63b3](https://github.com/non7top/justthebar/commit/f2f63b3e66d50711274f5dedbc430694ee5ecbb7))
* **ui:** shadow the text and outline the buttons on glass ([af86324](https://github.com/non7top/justthebar/commit/af8632446eb593d9daa3f17eac697b29fea91e28))
* **widgets:** add a hardware widget with ASUS temperatures, fan speeds and performance modes ([1990dfa](https://github.com/non7top/justthebar/commit/1990dfac8759c605c316d27e02595cd3d27ae7a7))
* **widgets:** add a memory widget with a bar for RAM and one for VRAM ([5b219d5](https://github.com/non7top/justthebar/commit/5b219d5f700ad94b947f15b88ac2f157c7af05b1))
* **widgets:** add a memory widget with a bar for RAM and one for VRAM ([e810003](https://github.com/non7top/justthebar/commit/e810003299d32d55646023e36da0d25886c816b7))
* **widgets:** add a model of widget containers ([7ecd9d0](https://github.com/non7top/justthebar/commit/7ecd9d03f1e9ea10816d65ff8aa83f627d72d0c6))
* **widgets:** add a now playing widget ([0b17dec](https://github.com/non7top/justthebar/commit/0b17decca0f32ab4ff35dcac5f79ae39e7b1b599))
* **widgets:** add a now playing widget ([d480a92](https://github.com/non7top/justthebar/commit/d480a92acb46a7f0d5217c9ffc9fd22366455def))
* **widgets:** add a vpn widget ([13d46a2](https://github.com/non7top/justthebar/commit/13d46a2ca9788b2a57c13b9c90b86c289a5b0eda))
* **widgets:** add a vpn widget and drag widgets to reorder them ([68f06ea](https://github.com/non7top/justthebar/commit/68f06eacabb47508bfc5f0caa76c0d6b6952a4bf))
* **widgets:** add a weather widget ([60bcc1d](https://github.com/non7top/justthebar/commit/60bcc1deefddcb59ea3b8d995e9b8812768b268a))
* **widgets:** add a weather widget located by IP or by a typed place ([5bdca76](https://github.com/non7top/justthebar/commit/5bdca76fe017e2f8f11b0ab583c921f3e41b3bce))
* **widgets:** add an AI usage widget showing limits and overburn ([05b5c70](https://github.com/non7top/justthebar/commit/05b5c70ce496e37616fe18a910e3660a07b4eacc))
* **widgets:** add an AI usage widget showing limits and overburn ([9cf4e8b](https://github.com/non7top/justthebar/commit/9cf4e8b1bd7c860d76301cd0d885d01efbf729d4))
* **widgets:** add an ASUS hardware widget ([1d0c94a](https://github.com/non7top/justthebar/commit/1d0c94a51f185395e12d41c46424bfb2043e47aa))
* **widgets:** add an exit address flag widget ([1810b92](https://github.com/non7top/justthebar/commit/1810b92a18a5a950be2901bb46635148c69b90d3))
* **widgets:** add an exit address flag widget ([d24c080](https://github.com/non7top/justthebar/commit/d24c0803e5abbb62454987816600fedf0d1bde48))
* **widgets:** animate the weather picture on hover ([ed27f2d](https://github.com/non7top/justthebar/commit/ed27f2d552e63f2e043013612bc1ecb991026e65))
* **widgets:** animate the weather picture while the pointer is on it ([0d3d286](https://github.com/non7top/justthebar/commit/0d3d2861e7e468f7e670470872562c925add2a0c))
* **widgets:** collapse and expand the weather panel with a middle click ([2b36cce](https://github.com/non7top/justthebar/commit/2b36cce1ca6b7ec57a026cb8d262bbe11eac07f6))
* **widgets:** collapse and expand the weather panel with a middle click on side bars ([d080959](https://github.com/non7top/justthebar/commit/d080959bd2f591f8808f5f418e710e93530c82c1))
* **widgets:** configure widgets from a right click and tidy the widgets window ([7782a9d](https://github.com/non7top/justthebar/commit/7782a9d111e59e694faba50f9dca0740893d1bf2))
* **widgets:** containers and an edit mode ([5d75bb3](https://github.com/non7top/justthebar/commit/5d75bb3019ab1518a6b157e3bf5b7008df006e50))
* **widgets:** drag widgets to reorder them ([48a88fe](https://github.com/non7top/justthebar/commit/48a88fe35e83e2093944d64e248c7467d6182992))
* **widgets:** draw the AI usage marks from a sprite ([3863186](https://github.com/non7top/justthebar/commit/3863186862d6418b1ee74fbce013eb77a1c66439))
* **widgets:** draw the weather with Meteocons pictures ([4aee6f5](https://github.com/non7top/justthebar/commit/4aee6f58b78504fc5686fa28d0ff70690939ca32))
* **widgets:** expand the now playing cover to a square with a middle click on side bars ([1a228f9](https://github.com/non7top/justthebar/commit/1a228f9ce03f8b4289fb60c3b528183b461a916e))
* **widgets:** expand the now playing cover with a middle click ([e10fa9f](https://github.com/non7top/justthebar/commit/e10fa9f4d0eb43a72b3026b9a18492b368200d9b))
* **widgets:** give the vpn widget its own row with the name and default gateway ([3753341](https://github.com/non7top/justthebar/commit/3753341319d2e62d57659860d8b929986e96ce50))
* **widgets:** lay widgets out in containers and arrange them in an edit mode ([72c204b](https://github.com/non7top/justthebar/commit/72c204ba4fc8e4cb928a58e48fa079a77c67b508))
* **widgets:** lead the VPN row with the default route and list other VPNs under it ([deab87e](https://github.com/non7top/justthebar/commit/deab87ea074c9cc0859194a70b3ff79d6b072411))
* **widgets:** lead the VPN row with the default route, and move widgets between bars ([573486b](https://github.com/non7top/justthebar/commit/573486be4952a1cbec96db8ea93931970d2f1219))
* **widgets:** let a cover stand two lines tall and scroll long lines round ([99f04af](https://github.com/non7top/justthebar/commit/99f04af87ee9781222dd00ecef5d702cccfa5dc0))
* **widgets:** make the clock a widget that can be placed in the rows of any bar ([6598d65](https://github.com/non7top/justthebar/commit/6598d65d714ea385448c919821cb9b7a31bcc872))
* **widgets:** make the clock and the Start button widgets ([855e00d](https://github.com/non7top/justthebar/commit/855e00d8a890918c485c78e60095155e5c848a38))
* **widgets:** make the Start button a widget that can be placed in the rows of any bar ([f89546b](https://github.com/non7top/justthebar/commit/f89546b745623de034289dc81aff6579387285c6))
* **widgets:** make the task list and the notification area widgets ([a39ebb9](https://github.com/non7top/justthebar/commit/a39ebb920998c0b6f78d104902c2f873ffbf92e1))
* **widgets:** make the task list and the notification area widgets ([85e986d](https://github.com/non7top/justthebar/commit/85e986db736a862eb63465b558b1764074d84e19))
* **widgets:** mark the cover on hover and turn volume with the mouse wheel ([6eb72be](https://github.com/non7top/justthebar/commit/6eb72bef5aa181b5ff829fdd66ce6e5d89634d10))
* **widgets:** mark the cover on hover and turn volume with the mouse wheel ([7e1cc02](https://github.com/non7top/justthebar/commit/7e1cc02af1ceefa011563d2960b654d1b134e449))
* **widgets:** mark the hardware readings with CPU and GPU icons ([806946a](https://github.com/non7top/justthebar/commit/806946a56ca08cea666b41ee7516ee4387d5ef19))
* **widgets:** mark whose limits the AI usage bars are ([e9dcd29](https://github.com/non7top/justthebar/commit/e9dcd29536b33fc54f083b90ffe209838838ad35))
* **widgets:** name the OpenVPN Connect profile in the vpn tooltip ([b15f167](https://github.com/non7top/justthebar/commit/b15f1675406f8c2509e93e8f34fe9fa5b509769d))
* **widgets:** preview the layout while dragging widgets and rows ([c9b0eaf](https://github.com/non7top/justthebar/commit/c9b0eaf9cfc33819b657b7f5e2addc52b1b5a6b5))
* **widgets:** put listed widgets on a bordered panel that glass shines on ([4f446d1](https://github.com/non7top/justthebar/commit/4f446d1bad874270666541043e08455707cdf2b3))
* **widgets:** put widget rows on any bar ([bfcc7c4](https://github.com/non7top/justthebar/commit/bfcc7c46c19ee5c1ad7ee486f037ebcb60b5f4e4))
* **widgets:** put widget rows on any bar ([1898924](https://github.com/non7top/justthebar/commit/189892403014521436db6e28329e0127552dab67))
* **widgets:** remake the widgets window in Aero style with previews and descriptions ([300782c](https://github.com/non7top/justthebar/commit/300782cf9354783daade0811e63dfec8121216b8))
* **widgets:** remake the widgets window in the Aero style with previews and descriptions ([ef2149f](https://github.com/non7top/justthebar/commit/ef2149ff4a43247ba071a3a3c225662141d2000c))
* **widgets:** say whether the vpn has the default route instead of the gateway address ([6eb79c8](https://github.com/non7top/justthebar/commit/6eb79c8e55290b8c10c13393a366633dc2935302))
* **widgets:** show a running Throne profile in the vpn widget ([d4e22d3](https://github.com/non7top/justthebar/commit/d4e22d3e46b6beee34fdc0a870c8aaafe29f2c54))
* **widgets:** show a running Throne profile in the vpn widget ([3f860e3](https://github.com/non7top/justthebar/commit/3f860e373cd21fd36a0db0a756afa9dc940adf43))
* **widgets:** show the town, feels-like and the next five hours on a wide side bar ([8510b25](https://github.com/non7top/justthebar/commit/8510b258fd0ea0fd1db4e9aa15b909422a85030a))
* **widgets:** show the vpn as its own row, keep bars on widget changes ([ab43d1b](https://github.com/non7top/justthebar/commit/ab43d1b98dbd389c828cc8607baf5d7d5ae7a6be))
* **widgets:** use the Claude mark and the Antigravity symbol in the AI usage widget ([4cf8125](https://github.com/non7top/justthebar/commit/4cf812539ace4919b0625537e3fa5cc2e0a9eada))
* **widgets:** widget settings windows and a drop preview ([659ea8d](https://github.com/non7top/justthebar/commit/659ea8d2493e1be5fd4c8c1f45d77dc20b38c61d))


### Bug Fixes

* **app:** check the sixth attempt at reserving before restarting ([04dd57f](https://github.com/non7top/justthebar/commit/04dd57fc2c502bd49bd498856bec0c8729f0d314))
* **app:** keep the bars on top and their space reserved ([66dd4e8](https://github.com/non7top/justthebar/commit/66dd4e8391d2933dd922dc4a0ac437f82e7c7105))
* **app:** put a bar back on top when it loses the topmost style ([cb1efca](https://github.com/non7top/justthebar/commit/cb1efca32ebaf4470dc3b7810dc78a00ba0e62d0))
* **app:** queue folds clicked while another group is still moving ([6ece32b](https://github.com/non7top/justthebar/commit/6ece32b129467db2cd01bb9874fa46ef74c88709))
* **app:** resize the buttons smoothly while a group folds ([fd9ebca](https://github.com/non7top/justthebar/commit/fd9ebcaab60312b6fcdfaf16e3861af777422e06))
* **app:** restart when a bar's space cannot be reserved again ([b4ce88e](https://github.com/non7top/justthebar/commit/b4ce88e2726f765c98d74c8882e611e525eb6beb))
* **app:** slide what is below a group as it folds and unfolds ([3e1ceed](https://github.com/non7top/justthebar/commit/3e1ceed349255a9eea20317b525532b1d3147bb6))
* **bar:** retry a refused topmost raise and restart when it stays refused ([c70c55d](https://github.com/non7top/justthebar/commit/c70c55dd4cebcce7c8406f27aeee848c7420523d))
* **calendar:** let more of the glass show through the panel ([e9bc97e](https://github.com/non7top/justthebar/commit/e9bc97e91c6ac9dd5b97aa906849ed9e35df2065))
* **fullscreen:** hide Explorer's taskbar at once when a screenshot overlay closes ([4aef645](https://github.com/non7top/justthebar/commit/4aef645da79fbd9cb127fb4f91c61f3f597260c1))
* **fullscreen:** hide Explorer's taskbar at once when a screenshot overlay closes ([9cc87cb](https://github.com/non7top/justthebar/commit/9cc87cb2335b8ba8a0ddc10cb6bb8acd2a6a704f))
* put the license and notices in the release zip ([38e48b2](https://github.com/non7top/justthebar/commit/38e48b2aa20118806ef3a7185659439862127047))
* rename the old files where the exe is, not one folder up ([dcfa75e](https://github.com/non7top/justthebar/commit/dcfa75ef908956afc6490414ffc85e6c85c7efae))
* **ui:** bring the tray, widgets and clock in after the buttons and flash each button box ([441a8a7](https://github.com/non7top/justthebar/commit/441a8a776fc8c7c45631e9708416c5ff77014ab7))
* **ui:** fade the aero sheen on side bars instead of splitting them in half ([0b5582f](https://github.com/non7top/justthebar/commit/0b5582f5cfcbf8b4a54d2f36409fcdd86ad2f2e2))
* **ui:** fade titles as a whole so that emoji do not show ahead of their buttons ([59a2963](https://github.com/non7top/justthebar/commit/59a296336ac7ad9bcec58d8d2e1e46b5a1dd374b))
* **ui:** give the preview popup a fading sheen instead of a half-height gloss ([a33c93f](https://github.com/non7top/justthebar/commit/a33c93f70ae40c8e75995618a163ef94b2a221a5))
* **ui:** keep the aero blur on the bar's own strip in the 3d renderer ([4896151](https://github.com/non7top/justthebar/commit/48961518e698d7a276be125fce39421e1a9e110e))
* **ui:** leave emoji out of the text shadow on glass ([e509a4e](https://github.com/non7top/justthebar/commit/e509a4eb3ae9bf3ddd4369f5c6c50764f44d2e5a))
* **ui:** show a button's background before its icon and title in the ripple ([a37081d](https://github.com/non7top/justthebar/commit/a37081d6b0c9cbabdcc19a00661b914ded565ee6))
* **ui:** slow the start-up ripple by half and hold it until the bar is drawing ([f5130b0](https://github.com/non7top/justthebar/commit/f5130b0eed6a2b70a94c52e66de64ade71cc966c))
* **ui:** thin the aero tint and sheen so the glass is not foggy ([e0cb56c](https://github.com/non7top/justthebar/commit/e0cb56cdad59a35618cc6696746468ed2391422e))
* **ui:** tone down the hover light and frame the button like Win7 ([b7830bc](https://github.com/non7top/justthebar/commit/b7830bca030ad2393b807ad9d07abf79454068d5))
* **ui:** tone down the hover light and frame the button like Win7 ([22932cb](https://github.com/non7top/justthebar/commit/22932cbe1d6264fda620a7c1a87c7d7529e3f709))
* **widgets:** darken the panel in the middle of the calendar and the widgets window ([56cef46](https://github.com/non7top/justthebar/commit/56cef4658cda952db07266fd6a51cfbc863f952f))
* **widgets:** do not bring a fixed part back once its widget is taken off ([646d652](https://github.com/non7top/justthebar/commit/646d65202bd5bb52024322db8ed7e35544dbf3f5))
* **widgets:** drop a widget on the task list to make a row above or below it ([c31b940](https://github.com/non7top/justthebar/commit/c31b9404002ba0677cbf32abd6faa61ffaa72dd3))
* **widgets:** drop new rows at the nearest boundary and remove rows dragged off ([7116e2e](https://github.com/non7top/justthebar/commit/7116e2eccc17c95df24acc82f17dec0d1b0eb2c3))
* **widgets:** drop the flat square over a hovered panel and tint its glow like a button's ([5cd9fa6](https://github.com/non7top/justthebar/commit/5cd9fa61b92989703a51f3c1273fdc5996eb86d6))
* **widgets:** give a widget dropped on another bar its own row ([ddcf079](https://github.com/non7top/justthebar/commit/ddcf079bed9653d30a4af1b66cb1f33030bf9902))
* **widgets:** give listed widget panels the glass face and hover glow of a button ([ad9a872](https://github.com/non7top/justthebar/commit/ad9a87241b2a7e31278117326dae9491c3b95601))
* **widgets:** give the weather cloud one large and one small hump ([25bab1f](https://github.com/non7top/justthebar/commit/25bab1f102b6d022e3482ab4883254602fabcf11))
* **widgets:** keep a task list only where its widget is once it is placed ([b71f622](https://github.com/non7top/justthebar/commit/b71f622fffb0104a54d11ad3c4b9dd2a9f778cb5))
* **widgets:** keep the bars when only the widget list changed ([8a547c4](https://github.com/non7top/justthebar/commit/8a547c4fc260cc5f8b2ad02d06efa9dae2cbc52e))
* **widgets:** keep the tooltip current and log what holds up the bar ([3f785f0](https://github.com/non7top/justthebar/commit/3f785f0029bfa360b86606e40f4c1d77fc787980))
* **widgets:** light a hovered preview like a button, pad panel text and drop its extra gloss ([351a878](https://github.com/non7top/justthebar/commit/351a8789745d83faa40acb2136f9f1919feb0457))
* **widgets:** mark the drop target, even out row heights and fill the cells ([427241d](https://github.com/non7top/justthebar/commit/427241d6d60edd8d28b054a6162d7e950ce07c0b))
* **widgets:** name the VPN endpoints running beside Throne's profile ([a739bb9](https://github.com/non7top/justthebar/commit/a739bb9791dcc8190974fa71bf5b2c662ddc8368))
* **widgets:** satisfy clippy in the flag widget ([c1b0b3c](https://github.com/non7top/justthebar/commit/c1b0b3c472edefd1d32711e7aed8033d0bf0ce75))
* **widgets:** shorten the hardware readings so they fit a side bar ([225ab90](https://github.com/non7top/justthebar/commit/225ab90890d65f1a33c39c19e75713a034ddd006))
* **widgets:** show every entry of the widgets window's list ([75a957b](https://github.com/non7top/justthebar/commit/75a957b8ed9374afec6d662f65ed8f6ad1ba7ea7))
* **widgets:** show the weather panel on a narrow side bar ([ef47ca2](https://github.com/non7top/justthebar/commit/ef47ca21d5c0040ca3944ed9a0600dd88d1adab2))
* **widgets:** show the weather panel on a narrow side bar, with fewer hours ([4cf5c53](https://github.com/non7top/justthebar/commit/4cf5c5353af24fdec6ae746e80a4744482435fec))
* **widgets:** stack two-line widgets under their icon in narrow cells ([5d23a9e](https://github.com/non7top/justthebar/commit/5d23a9e381d94ee6cd151306553ec322588820b0))
* **widgets:** take the GPU temperature from the display driver when the ASUS sensor has none ([73a91b6](https://github.com/non7top/justthebar/commit/73a91b68a59760fb329b947b78f74fe3e80eeb26))
* **widgets:** take Throne's default route from its routing profile and name its endpoints ([f25b7d9](https://github.com/non7top/justthebar/commit/f25b7d90a2653425e774cdfb29bd9be7ce3b281d))
* **widgets:** turn volumes on their own thread so that the wheel does not stall the scrolling text ([fcfd6fe](https://github.com/non7top/justthebar/commit/fcfd6febd8727105cb7f785b7ea2c687cfeb4af5))
* **win:** reserve the edge again for a flush bar that has not moved ([37e8e50](https://github.com/non7top/justthebar/commit/37e8e50346d3e3b158d55327489e95d24bd5f340))

## [0.9.0](https://github.com/non7top/justthebar/compare/v0.8.0...v0.9.0) (2026-12-25)


### Features

* **bar:** wire 3d lens effects, group dragging, alert ripples, and overhang click-through ([464d22b](https://github.com/non7top/justthebar/commit/464d22b1ab84b613e941718ba06f61e576ca54ec))
* **lens:** add spherical zoom, rubber state alerts, water ripples, and drag springs ([adb3a92](https://github.com/non7top/justthebar/commit/adb3a92da48b938166666e83c71435177ce272f7))
* **ui:** add 3d DirectComposition renderer option with inner overhang ([033dd72](https://github.com/non7top/justthebar/commit/033dd7298f05a948556dcc065dc6c949dd7956b1))
* **ui:** add 3d renderer with spherical zoom, wobbles, and drag effects ([bdf888f](https://github.com/non7top/justthebar/commit/bdf888f76b3809250dc486119500bd946c61c676))


### Bug Fixes

* **alerts:** stop a flashing window toggling after its title leaves the prompt state ([06fa7c1](https://github.com/non7top/justthebar/commit/06fa7c1b7bff73667fe407250543d7b881e166c8))
* **alerts:** stop flashing buttons from blinking instead of rippling ([cd7a389](https://github.com/non7top/justthebar/commit/cd7a389d5194e70b51b5fb66fe2bee4968f0acef))

## [0.8.0](https://github.com/non7top/justthebar/compare/v0.7.0...v0.8.0) (2026-12-17)


### Features

* **tasks:** scroll long button titles on hover or always ([3025e74](https://github.com/non7top/justthebar/commit/3025e749adfec3f43ae84f6c200f5fcdad1a6639))
* **tasks:** scroll long button titles on hover or always ([f8dae57](https://github.com/non7top/justthebar/commit/f8dae57cc3cace1615019fa82d8e78384deef715))


### Bug Fixes

* **tasks:** bring back a smaller indent for grouped windows ([0bfac19](https://github.com/non7top/justthebar/commit/0bfac19b629165de9b109516430f29783bde0dc1))
* **tasks:** bring back a smaller indent for grouped windows ([0bb1469](https://github.com/non7top/justthebar/commit/0bb1469747a5cb922bf652b2e6359dd6702905a3))
* **tasks:** drop the child indent and repeated icons in grouped windows ([5a8e868](https://github.com/non7top/justthebar/commit/5a8e8683df4ae625af5791f4a309547a3b1608f6))
* **tasks:** drop the child indent and repeated icons in grouped windows ([ef98bf1](https://github.com/non7top/justthebar/commit/ef98bf1b5a7fb6d5fa883090342279df5b2199eb))
* **tasks:** keep the window order across a restart ([2050cf0](https://github.com/non7top/justthebar/commit/2050cf0f442d73be323a7e0661ae17b227eb7c71))
* **tasks:** keep the window order across a restart ([6072b80](https://github.com/non7top/justthebar/commit/6072b806bef615ea9dbe084a824125255dc3f95c))

## [0.7.0](https://github.com/non7top/justthebar/compare/v0.6.0...v0.7.0) (2026-12-16)


### Features

* **bar:** bring a window up while a drag rests on its button ([09b046e](https://github.com/non7top/justthebar/commit/09b046e42fca6a12874716e249f5780aaed925f9))
* **bar:** bring a window up while a drag rests on its button ([f731c89](https://github.com/non7top/justthebar/commit/f731c89e6246ee934a43e37e7ed2669ca67a2115))


### Bug Fixes

* **win:** bump windows-core pin to 0.101 and group windows crates in Dependabot ([f072e0e](https://github.com/non7top/justthebar/commit/f072e0e596d19bcf4886693a6f1ac4ca13c4c390))
* **win:** bump windows-core pin to 0.101 and make the drop target Send + Sync ([09fcd67](https://github.com/non7top/justthebar/commit/09fcd6726f16c639aa3c6d46eaa148a4f2ebc211))


### Dependencies

* bump serde from 1.0.229 to 1.0.230 ([94dbfb3](https://github.com/non7top/justthebar/commit/94dbfb3d08651614fdbd366eb1b2a096f30b2b38))
* bump serde_json from 1.0.154 to 1.0.157 ([e70a91b](https://github.com/non7top/justthebar/commit/e70a91be2d70d33ad8a99f60305b23e3511abeb5))
* bump windows from 0.62.2 to 0.101.0 ([a33e9df](https://github.com/non7top/justthebar/commit/a33e9dfdbe858c29e3e2eb6dfa2282321eb608f5))

## [0.6.0](https://github.com/non7top/justthebar/compare/v0.5.0...v0.6.0) (2026-12-06)


### Features

* **config:** ship portable UX defaults and fix clock format escaping ([7c3cef3](https://github.com/non7top/justthebar/commit/7c3cef3fd100a64b64229aa102d90491e06425bc))
* **config:** update default bar configuration and ship jtb.json ([10978bc](https://github.com/non7top/justthebar/commit/10978bcdccf26afe9e8ceac220d97aa66e39b655))


### Bug Fixes

* **settings:** show and edit newlines as \n in clock format ([333cbf9](https://github.com/non7top/justthebar/commit/333cbf95cd2f946b0e3c6e97c991068791b7fe8d))

## [0.5.0](https://github.com/non7top/justthebar/compare/v0.4.0...v0.5.0) (2026-12-06)


### Features

* **bar:** a close button slides in from the screen edge on a hovered window button ([003735a](https://github.com/non7top/justthebar/commit/003735a85de9f14703d6fae4903f9a60bd058ce4))
* **bar:** a close button slides in from the screen edge on a hovered window button ([fd8cb87](https://github.com/non7top/justthebar/commit/fd8cb87ff54859402ac346732b7ba0427a9f2d64))
* **grouping:** pair apps via Ctrl+drag and unpair via context menu ([1255a8f](https://github.com/non7top/justthebar/commit/1255a8fd2ce54adbcdba2500c1c204dcc4817666))
* **grouping:** pair apps via Ctrl+drag and unpair via context menu ([8c1c65a](https://github.com/non7top/justthebar/commit/8c1c65ad1e1dff733cc50b94a8fb1f9529076757))
* **grouping:** rename group headers from the context menu ([44ca093](https://github.com/non7top/justthebar/commit/44ca09368787f778fdcde4893a7f328add3a381a))
* **menu:** add About menu entry and window ([09e050f](https://github.com/non7top/justthebar/commit/09e050f529fce226d10979d5e3c4dd5ca5708439))
* **menu:** add About menu entry and window ([52e01b3](https://github.com/non7top/justthebar/commit/52e01b371aa624c8a449825d6053cd8e8fead269))


### Bug Fixes

* **about:** auto-size window to text and add layout hierarchy ([20bd3eb](https://github.com/non7top/justthebar/commit/20bd3eb29b8e018eaee838ca66e94f0061528e2e))

## [0.4.0](https://github.com/non7top/justthebar/compare/v0.3.0...v0.4.0) (2026-11-27)


### Features

* **mouse:** middle click on a window row launches a new instance ([aefac10](https://github.com/non7top/justthebar/commit/aefac10f2e924509dea3af53b826a6111560493c))
* **mouse:** middle click on a window row launches a new instance ([d7ef091](https://github.com/non7top/justthebar/commit/d7ef091f959aa5b51cf4a84b7ecc919e92b8e5d5))

## [0.3.0](https://github.com/non7top/justthebar/compare/v0.2.0...v0.3.0) (2026-11-24)


### Features

* **app:** --version flag, and version and provenance claim in the exe and hook DLL resources ([0342c1d](https://github.com/non7top/justthebar/commit/0342c1d90644549190331430141bcf51c42e7ad0))
* **installer:** per-user installer, --version and a signed release with Sigstore attestations ([0a3d9b6](https://github.com/non7top/justthebar/commit/0a3d9b6a542c9e58c020b648a0dd63756b3c2c05))
* **installer:** per-user NSIS installer that quits the running bar, replaces the files and offers a restart ([621228e](https://github.com/non7top/justthebar/commit/621228e8189fef2ec663bca72234e6d1f2e5980a))

## [0.2.0](https://github.com/non7top/justthebar/compare/v0.1.0...v0.2.0) (2026-11-24)


### Features

* **widgets:** a fat battery on its side with the number on it, glyphs centered on their ink ([5ede4f0](https://github.com/non7top/justthebar/commit/5ede4f0b2a3546661063a9ab3ba9caf8c2dc19fb))
* **widgets:** measured cells, stacked layout, drawn battery and volume icons, power cable state ([095ce86](https://github.com/non7top/justthebar/commit/095ce86b43f2d8b38b231e6282ced5605230ae76))
* **widgets:** scale the row down to a minimum before stacking, no labels on volume and battery, larger battery icon ([68a8007](https://github.com/non7top/justthebar/commit/68a80072863c405317348813ed2f9ed6b90d9673))
* **widgets:** show the input language as a two letter code ([5569806](https://github.com/non7top/justthebar/commit/556980610a9f2a4618a11226df5d6f0853e835d1))
* **widgets:** the battery is blue while the power cable is connected ([7b42e50](https://github.com/non7top/justthebar/commit/7b42e508409bc51796cb7d88996c6edc28acd555))


### Bug Fixes

* **startart:** handle the optional output buffer size of png 0.18 ([8fe7c21](https://github.com/non7top/justthebar/commit/8fe7c21480bcaefce699b308f583b81b1b0ea3d0))
* **startart:** read the PNG from a cursor, as png 0.18 needs a seekable reader ([3d959f3](https://github.com/non7top/justthebar/commit/3d959f38bde34b1fbe9a9168d195f5e306e68d65))
* **widgets:** draw the battery as tall as the signal glyph ([5299028](https://github.com/non7top/justthebar/commit/529902842e48d48de5d05e077bd3f0adfc0dcff7))
* **widgets:** fit the side bar widgets with scaled, measured cells, drawn battery and volume icons and no SSID polling ([cfd817d](https://github.com/non7top/justthebar/commit/cfd817ddf10104c4e62374069553d8f142f3cf50))
* **widgets:** read the Wi-Fi name only for the tooltip, add the volume bars and battery number, scale the row up and down ([7e6551a](https://github.com/non7top/justthebar/commit/7e6551aae3d3f4b5a1fd142cde9b2f90fa11f081))
* **widgets:** wrap bar widgets onto a second row on a side bar instead of shrinking them and cutting the labels ([e412830](https://github.com/non7top/justthebar/commit/e41283089d5e25a697b47a3fed06437706498739))

## 0.1.0 (2026-11-21)


### Features

* a lone Windows key press opens the Start menu at the bar's Start button ([410bf68](https://github.com/non7top/justthebar/commit/410bf68ee8bc2829f55c0f48a195626e67da1311))
* accordion headers for windows of one app, launch on click, fold on middle click ([162fbec](https://github.com/non7top/justthebar/commit/162fbec105af6ff42f0a9cc179797e5751cf7049))
* add month scroll buttons and anchor calendar to current month on top ([3e6631a](https://github.com/non7top/justthebar/commit/3e6631a70b7d6305fa4e73a7cbc7fbe6fef05ed1))
* add remote restart and quit commands ([ce5829a](https://github.com/non7top/justthebar/commit/ce5829a71aed48e23c026dd1da630607f73ea8d6))
* advanced options window built from a schema, opened by right click on the bar ([98dd094](https://github.com/non7top/justthebar/commit/98dd094ba00d97c527d9e15d43bdb372a7f114eb))
* advanced options window built from a schema, opened by right click on the bar ([3b4beff](https://github.com/non7top/justthebar/commit/3b4beff3c5ac0a80339942aeffafce14a1731ea9))
* answer ABM_GETTASKBARPOS with the bar whose Start button was clicked ([81dcb2e](https://github.com/non7top/justthebar/commit/81dcb2e38a88ae39a897361779dd157141c46e29))
* answer icon rectangle queries so apps place their menus at the icon ([a8ebd21](https://github.com/non7top/justthebar/commit/a8ebd215d86dac5143ec29e75b19ffaa1db1abac))
* AppBar taskbar engine with per-monitor task buttons ([906d811](https://github.com/non7top/justthebar/commit/906d811cfa145a68c2a9f2e46f19f357efa74650))
* AppBar taskbar engine with per-monitor task buttons, widgets, and flyout hook ([8aedb12](https://github.com/non7top/justthebar/commit/8aedb12321cf83e37060592925cd1040b600f257))
* calendar navigation buttons and top month anchoring ([2ae2c42](https://github.com/non7top/justthebar/commit/2ae2c42599c72f1591d1c552d5a6d7615f18620a))
* clicking the language widget shows the input language popup ([04ca1cc](https://github.com/non7top/justthebar/commit/04ca1cce4d0187ac445d0e018c77f12c4a00f713))
* clock formatting and native month calendar popup ([636f23f](https://github.com/non7top/justthebar/commit/636f23f6a4870981a3f794cc479984837b9799b7))
* config skeleton with appearance, tasks and reserved grouping sections ([6a31437](https://github.com/non7top/justthebar/commit/6a31437f9346f5448b0d478ef827f347b10f1798))
* configurable clock format with multi-line alignment ([6e475ba](https://github.com/non7top/justthebar/commit/6e475ba163e650df31d595e384c301feaa71a47b))
* configurable mouse actions for headers and windows ([b91c0f0](https://github.com/non7top/justthebar/commit/b91c0f033413cfde363519750e95a946ad76bd1c))
* decode notify icon packets ([6589109](https://github.com/non7top/justthebar/commit/65891095be4165d49cc4345937315da5c12f6232))
* dim the buttons of minimized windows ([df8e06b](https://github.com/non7top/justthebar/commit/df8e06b20f75e458db81a5778623523a5527aaeb))
* drag to reorder, drop to pin, right-click menu and persistent bar state ([e71bf78](https://github.com/non7top/justthebar/commit/e71bf78889a3617819c2a62dd91ca71ed82fb46c))
* drag windows within a group, log drags ([76c00bf](https://github.com/non7top/justthebar/commit/76c00bf14e9d684cd9ea60e6c4eddb20c8fe4725))
* draw tray icons on the tray bar ([13a0ab5](https://github.com/non7top/justthebar/commit/13a0ab5c0372d05f1be5d3f563af9890de623229))
* drop tray icons of exited apps and follow an Explorer restart ([1b6fddd](https://github.com/non7top/justthebar/commit/1b6fddd70fe0bb6890774bc7b4d32d9e913c6b13))
* forward tray icon clicks and hover to the owning app ([90f104f](https://github.com/non7top/justthebar/commit/90f104fd8c3de2401b288e06a43af982c4780681))
* header click folds, middle click launches ([ba60333](https://github.com/non7top/justthebar/commit/ba60333f84adfae108e83127382b57ed354c426e))
* highlight the task button under the mouse ([f8b658b](https://github.com/non7top/justthebar/commit/f8b658b0bc19496623eb609fb9b11756922175fa))
* language click switches the layout directly, larger widget glyphs ([8821cb4](https://github.com/non7top/justthebar/commit/8821cb4d1bce166adbaeebdbff6308a45f193ebc))
* language widget opens a menu of the installed keyboard layouts ([d2bc8ca](https://github.com/non7top/justthebar/commit/d2bc8cabf7ef0702c16ea8c559b03a9c3689c593))
* leave Explorer's quick settings icons (power, network, volume) out of the tray ([214f4fd](https://github.com/non7top/justthebar/commit/214f4fd475adcfc0cff33b280d95b70e965f1db9))
* log the flyout's visual frame bounds after moving it ([e5183e9](https://github.com/non7top/justthebar/commit/e5183e94648e4cd2b7778276b426e11094ddfc52))
* mark buttons whose window title changed with an orange stripe ([d622a8e](https://github.com/non7top/justthebar/commit/d622a8e3db59d8c651844fb9aa490358013c7dfc))
* mark windows that flash for attention ([263799d](https://github.com/non7top/justthebar/commit/263799d0849ebacc2e1a23eee93b3cff370adab7))
* model accordion groups of windows by executable ([3fd722b](https://github.com/non7top/justthebar/commit/3fd722b25d1c21e24ea8032c9f076e5ec99fbc4a))
* move Open-Shell's button under the Start button before toggling the menu ([4a7d8c2](https://github.com/non7top/justthebar/commit/4a7d8c2fb45ead32138457d743c0c8c37ba8ca2c))
* move the quick settings flyout next to the bar whose widget was clicked ([6943091](https://github.com/non7top/justthebar/commit/69430916c090ee8c8fc9119760e4a0cc76af29e0))
* multi-month stacked calendar view ([cab2b13](https://github.com/non7top/justthebar/commit/cab2b1306808bcc5b641219cad6354246e016af0))
* open the Start menu in process by default ([1919d02](https://github.com/non7top/justthebar/commit/1919d0272430303bb7de825f550432835c39f28c))
* optional in-process Open-Shell menu with explicit placement (start.in_process) ([369f3dc](https://github.com/non7top/justthebar/commit/369f3dc5da84c499a3054e0c4ccab1564ab71aa0))
* place the quick settings flyout from inside ShellHost with a small hook DLL ([fe782e2](https://github.com/non7top/justthebar/commit/fe782e20de8d85951e69ac9338d9a1d81ea0d443))
* popup month calendar control on clock click ([1c7cec4](https://github.com/non7top/justthebar/commit/1c7cec4d18a9405431af4de5c48bd3a628ae3c9d))
* post Open-Shell's toggle message to Explorer instead of starting StartMenu.exe ([acdf36f](https://github.com/non7top/justthebar/commit/acdf36f5a47a8a92827853fc5e2b4734e81952e5))
* read Start button art in Open-Shell's strip format ([09b6009](https://github.com/non7top/justthebar/commit/09b600966eb567628647b9a6533d3bb5cd769d86))
* right click on the Start button shows Open-Shell's menu, Shift+right click the Win+X menu ([c84fdca](https://github.com/non7top/justthebar/commit/c84fdca2279f9982ac93307cb5d4149f8a6ff211))
* shell helpers for file drops, shortcuts and popup menus ([7d1c2e9](https://github.com/non7top/justthebar/commit/7d1c2e92244ac9feee290f606674193716ce90ee))
* show the app icon on pin headers ([2a3b961](https://github.com/non7top/justthebar/commit/2a3b961425ad92177db7156163d70155d489c80f))
* show the dragged button and where it will land ([e4f8f33](https://github.com/non7top/justthebar/commit/e4f8f33b78c5aea5bcd2fc5c7d604eebfb78b578))
* start button section in the config ([d930b84](https://github.com/non7top/justthebar/commit/d930b84ac5e602ea89c9d2a624dc8136345f9245))
* Start button with art, a mix fade and a drawn fallback ([6501009](https://github.com/non7top/justthebar/commit/6501009d9221d63e7bec27def37a776cc64ac1d4))
* start.menu auto uses Open-Shell when installed, else the built-in menu ([628a9e0](https://github.com/non7top/justthebar/commit/628a9e08ec98768a5fbe7cd370a98759baf138e4))
* start.size sets the Start orb size ([8a4b771](https://github.com/non7top/justthebar/commit/8a4b771023825e8ea982a20a99ac8a72e4088d32))
* state model for fold, order and pins added from the bar ([8626872](https://github.com/non7top/justthebar/commit/86268721a4365ebfccaaf5025f286c8e7ccd2a52))
* stock flat two-pane start menu widget ([e8c775c](https://github.com/non7top/justthebar/commit/e8c775c15565de4fb53e2a05021c92c233f16a7a))
* stock flat two-pane start menu widget ([4c0447b](https://github.com/non7top/justthebar/commit/4c0447b9c0369fcff96bd793755eee910e2311cb))
* stretch Explorer's hidden taskbar window to our bar when the Start menu opens ([7bd87eb](https://github.com/non7top/justthebar/commit/7bd87ebbb4d6d562aec96cc3a9fa995e04c66b79))
* support multi-month stacked calendar view ([9064a0f](https://github.com/non7top/justthebar/commit/9064a0f187733f89d1e9047385d01b6b798be96d))
* tint the battery glyph green while charging and red when low ([8c31132](https://github.com/non7top/justthebar/commit/8c311327718da526c57f3ae16226b0fe4d11ef3b))
* tooltip for tray icons ([58a1896](https://github.com/non7top/justthebar/commit/58a18969086d336598a1e092e956d406282ae350))
* tray icon model in core ([b883882](https://github.com/non7top/justthebar/commit/b8838825fe327f780ce19158ea26c8afe5daeaa3))
* tray section in the config ([c2bf282](https://github.com/non7top/justthebar/commit/c2bf28243c7394fee1596be8a4fbd8e633ce2ba0))
* tray window that logs notify icons and forwards the rest to Explorer ([0957192](https://github.com/non7top/justthebar/commit/0957192100d209014f3537c548df4466c3702abd))
* tray.hide drops the icons of listed executables ([1773740](https://github.com/non7top/justthebar/commit/17737407dcde8a2f82eef29b256bc8d385e06d4f))
* unpin config pins by hiding them in the state file ([cd44a51](https://github.com/non7top/justthebar/commit/cd44a51cfc037207acede51d0ac9889fce46461c))
* validate custom groups and pins when the config loads ([adb0448](https://github.com/non7top/justthebar/commit/adb0448f39babe84558e9ce5a397f221bc6e2582))
* volume and network widgets, battery opens quick settings ([3cab7ad](https://github.com/non7top/justthebar/commit/3cab7ad9af1dc458cb88a5a2881a0ad43811c6d9))
* widget framework with battery and language widgets ([4491384](https://github.com/non7top/justthebar/commit/44913840b7fc0d329db74eb030c8bcd133e37a48))
* widgets on the bar itself or in the tray, three letter language code ([fb050e1](https://github.com/non7top/justthebar/commit/fb050e1b28a4bcb4733353d9912401e1823c6966))
* window activity lifecycle and notification rules for coding agents ([28ba867](https://github.com/non7top/justthebar/commit/28ba8673383ee739520357c2e152839bc58841ac))
* window activity lifecycle and notification rules for coding agents ([bde5960](https://github.com/non7top/justthebar/commit/bde5960c9b1d2f773d8d033817c3e46ce0bf7d70))


### Bug Fixes

* a click on the bar no longer takes the foreground, so the active window's button minimizes ([26e81a2](https://github.com/non7top/justthebar/commit/26e81a2be766f626e42e5c4de25f2fb5eb0bc295))
* a click that dismisses the flyout does not reopen it ([a18160b](https://github.com/non7top/justthebar/commit/a18160b107f01b04595b718de4fd9faa21eea7f0))
* cap the Start orb at 54 px and center it on thick bars ([caee8dd](https://github.com/non7top/justthebar/commit/caee8ddf2b75eae15964b43cb18307fb682b4615))
* do not hold the widget list borrowed while a click opens a URI ([0958c07](https://github.com/non7top/justthebar/commit/0958c0746e4de92b3bfedcf5a3aafe6ff7d66547))
* do not hold the Windows key after switching the input language ([2995312](https://github.com/non7top/justthebar/commit/29953129dca40b3136709001a1c79ece633fe77d))
* do not move the flyout after the hook placed it, keep y on side bars, use the bar's dpi ([442ab47](https://github.com/non7top/justthebar/commit/442ab47e0935967dd614d436575fd4ced33c615f))
* do not send Win+A while the flyout is open, log whether the click closed it ([b103072](https://github.com/non7top/justthebar/commit/b1030722966a96e98dfab17c1579a919330cbf69))
* embed a supportedOS manifest so Open-Shell's library sees Windows 10 ([0b8f916](https://github.com/non7top/justthebar/commit/0b8f9162678b06ff8413c40d5c55ed32fcfa5802))
* **fullscreen:** leave the bars alone while a fullscreen window is up ([32c7d2e](https://github.com/non7top/justthebar/commit/32c7d2e3b49d8b08166c85e119c58486ff45f479))
* give every hook DLL build its own message and subclass so a new build replaces a loaded one ([daa6712](https://github.com/non7top/justthebar/commit/daa6712ffa6c598577724e066a9fc9e058d369dd))
* give the in-process menu its own comctl32 v6 context and close its managers on exit ([439d88e](https://github.com/non7top/justthebar/commit/439d88ed402898422aff28e66fa179c73bea3d2c))
* hide minimized windows into the bar at startup and after an Explorer restart ([26778a5](https://github.com/non7top/justthebar/commit/26778a5a7e06e4eecbcf8cba7dfe372a6fceedb3))
* hold shell changes for 6 s after a fullscreen window and log what it was ([05a7e03](https://github.com/non7top/justthebar/commit/05a7e03fcaad5dbea22619db18daadc3891a4674))
* keep Open-Shell's button at the Start button until the menu has opened ([20a5156](https://github.com/non7top/justthebar/commit/20a515673fa3b7c2c90c6b6396cbaea75386c4ca))
* keep the bars behind a fullscreen window on their monitor ([5ec5b75](https://github.com/non7top/justthebar/commit/5ec5b7566433f50dcb40bca05b190d3c2d3dff44))
* lay the bars out once after a burst of display changes, not while a fullscreen window is up ([c2d9fc3](https://github.com/non7top/justthebar/commit/c2d9fc3b6f900b7194bf1ae1dedcfaae48ccb5ec))
* **layout:** keep the bars when a display change leaves the monitors the same ([4118446](https://github.com/non7top/justthebar/commit/4118446c49d6189ef6956a369a3cbcc470b21cd5))
* let Explorer take the foreground for the direct toggle, log Open-Shell's geometry per click ([ac57a59](https://github.com/non7top/justthebar/commit/ac57a598ec46786265ccd9a514d0499c592c5423))
* load Shcore.dll so Open-Shell reads the clicked monitor's DPI ([d48071c](https://github.com/non7top/justthebar/commit/d48071ca327773db360fa438d28fac3926b0fd2b))
* log the foreground window on fullscreen changes ([3593c23](https://github.com/non7top/justthebar/commit/3593c23b9013fb98e93e404d608f05daa4a416eb))
* log the language switch and also ask the focused control ([6e75e8f](https://github.com/non7top/justthebar/commit/6e75e8fbed128d90b42ec3147bdf6e4efad61090))
* measure the clicked monitor's DPI for the in-process menu (built, not tested) ([7138e70](https://github.com/non7top/justthebar/commit/7138e702a0e95ab520f1efa08de37a433faf82ab))
* minimize and restore task windows with system commands and log the result ([a092288](https://github.com/non7top/justthebar/commit/a092288edb43338bcd0cfd1f0ba293e32fbb5dc1))
* move the parked flyout window once before the first open so the hook can place it ([d357f3c](https://github.com/non7top/justthebar/commit/d357f3cfafb969fd1d3749a9249571cf8043c937))
* open quick settings with Win+A instead of an unconfirmed URI ([900bed9](https://github.com/non7top/justthebar/commit/900bed9cb36c071f8cee7124c802f845c1164fcb))
* open the Win+X menu by posting its hotkey to Explorer's taskbar ([65b5ad4](https://github.com/non7top/justthebar/commit/65b5ad4e6eebbce1309becb64b6636c4893d4d13))
* Open-Shell is the default start menu; language menu reopen, stock menu DPI, first flyout position ([69438c9](https://github.com/non7top/justthebar/commit/69438c9c5a1199a9c557cdf653b463b86967e8fe))
* place bars flush at startup unless Explorer was already auto-hiding before we hid it ([df0a038](https://github.com/non7top/justthebar/commit/df0a0382423c73d3cc86a35713f0ffabc50e95b8))
* place the flyout from its size at the show, a new window has none ([de73428](https://github.com/non7top/justthebar/commit/de734281d0bd04d1bd3f0dcd4d12335776ba878c))
* pre-move the flyout also when the shell hides it by cloaking ([d5c0444](https://github.com/non7top/justthebar/commit/d5c0444863275ea69d5fc8e6ce181a0d23877eba))
* rebuild the appbar registration when re-sending the position does not reserve the space ([0bdc3fd](https://github.com/non7top/justthebar/commit/0bdc3fd3106c395a61f3eae0530f4c0a1d18e9c1))
* refuse a tray modify for an unknown icon instead of adding it; drop tray.hide ([8c32ada](https://github.com/non7top/justthebar/commit/8c32ada3076cad101c0304bb308daa382085bfae))
* refuse a tray modify only for an icon its app deleted ([fb4b0a5](https://github.com/non7top/justthebar/commit/fb4b0a5e0dacfbc89927ec20ac34c5bb5cb6b645))
* reserve the bars' space again when Windows resets the work area ([f6a0914](https://github.com/non7top/justthebar/commit/f6a0914f97850c6a74eaca51ba17ad91f4c3ea8b))
* run Open-Shell's menu on a thread of its own so the bar does not freeze ([e39512e](https://github.com/non7top/justthebar/commit/e39512e2b6153605adf7e69cd0d43d1608c74e2a))
* satisfy clippy in the Open-Shell log reader ([5e4306a](https://github.com/non7top/justthebar/commit/5e4306ab4461faa8a505cc583e418fdd6b173890))
* set the work area directly when Explorer ignores the appbar messages ([960204c](https://github.com/non7top/justthebar/commit/960204cd3c0606102bd81dbf1ef9092dded0c2e6))
* shrink icons with an area average before upload, so the large Start art is not aliased ([65bce19](https://github.com/non7top/justthebar/commit/65bce1982099d50911bc085977c7b386ef0d2b0e))
* size tray tooltips without TTM_GETBUBBLESIZE, which crashed comctl32 ([65b42f6](https://github.com/non7top/justthebar/commit/65b42f6ef3e5387352dc0b19eae72bcba217f334))
* **start:** do not reopen Open-Shell's menu that the Start press closed ([8b4e475](https://github.com/non7top/justthebar/commit/8b4e4756012f51e9282bf69a46e46f0363b4d4bc))
* stop Explorer-side Start buttons taking focus from fullscreen games, leave the taskbar alone during them ([d2bb1fb](https://github.com/non7top/justthebar/commit/d2bb1fbbd08e024ebf81658789d97b4c3c3e8e31))
* stop moving the quick settings flyout once a click is closing it ([155ee64](https://github.com/non7top/justthebar/commit/155ee641cd4ca030e0f49f96e42f874626ca52c9))
* stop setting the work area directly, refuse modifies of unknown tray icons, log what Explorer holds for a bar ([69b5231](https://github.com/non7top/justthebar/commit/69b5231057b1c2e73a6453aaea444b18b05600bc))
* the Start menu Explorer entry opens This PC like Open-Shell's default ([6900d4a](https://github.com/non7top/justthebar/commit/6900d4a188297442ff18b3f1d434543751003335))
* **tooltip:** let the pointer pass through the tray tooltip so it stops blinking ([8be07dc](https://github.com/non7top/justthebar/commit/8be07dc7c1592b81175b9d9df561b93d6860f244))
* **tray:** drop the microphone icon when no app is using the microphone ([070dbbc](https://github.com/non7top/justthebar/commit/070dbbc354171618fab999a7e05ea22ff4d48f76))
* **tray:** refuse modifies of an icon the same program deleted, even from a new instance ([6e2118c](https://github.com/non7top/justthebar/commit/6e2118ca7f486aa3e9aeda48e9f96da8546766c4))
* widgets in one row on side bars, quick language refresh, volume COM init, adapter fallback for network ([8f41b64](https://github.com/non7top/justthebar/commit/8f41b64b7aae67bec01f30649c7841b239055323))
* **widgets:** show a red crossed globe when the network is not connected ([5de939e](https://github.com/non7top/justthebar/commit/5de939e0cc2ab9432742b69cecf5d94acb894528))
