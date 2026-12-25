# 04. 결정 기록 (serge)

> 기준일 2026-12-25 · 결정은 **확정**이며, 이전 기록의 제안과 구현 상태는 각 항목에 표시합니다.

`serge`의 설계 결정과 그 근거를 추적합니다.

## 열려 있는 결정

현재 3건입니다.

- **#5 · 정적 사이트의 URL 형식** (제안, 2026-12-08). 아래 "정적 호스트" 기록의 export가 라우트를 어떤 파일 이름으로 쓰고, 어떤 주소를 canonical로 둘지입니다. 사용자가 정할 것은 아니고, 확인 결과에 따라 고릅니다.
  - **기본**: 끝 슬래시 없는 canonical(`/docs/install`)과 `<path>.html` 파일입니다. serge의 라우트 패턴이 끝 슬래시를 금지하기 때문입니다(`crates/serge-web-ssr/src/manifest.rs:198`).
  - **확인하지 않은 것**: `/docs`와 `/docs/{section}/{page}`처럼 `docs.html`과 `docs/` 폴더가 함께 생길 때 Cloudflare Pages가 어떻게 답하는지입니다. 2026-12-08에 Pages 문서를 요약으로 읽어 `/x.html`은 `/x`로, `/x/index.html`은 `/x/`로 보낸다는 것은 확인했지만, 이 충돌에서의 동작은 확인하지 못했습니다.
  - **두 형식 모두 준비됨 (2026-12-14)**: 정적 export는 기본 형식을 쓰고, `site = { .., trailing_slash = true }`로 끝 슬래시 형식을 씁니다([정적 export](03-adapters-and-pipeline.md#static-export)). fixture를 올리려면 사용자의 Cloudflare 접근(API 토큰과 계정 ID, 또는 `wrangler login`)이 필요해 아직 올리지 않았습니다. fixture는 사이트 fixture의 정적 export 자체이고(`docs.html` 옆에 `docs/install.html`), 올린 뒤 `python3 apps/serge-site/tests/probe_pages.py <주소>`가 아래 경로들의 상태·`Location`·헤더를 표로 적습니다.
  - **정하는 방법**: [`05-implementation-plan.md` §5](05-implementation-plan.md#polish-site) 계획의 M1 첫머리에 이 충돌을 담은 fixture를 미리보기(`*.pages.dev`)에 올립니다. `/docs`, `/docs/`, `/docs.html`, `/docs/a`, `/docs/a/`, `/nope`의 상태 코드와 `Location`을 기록합니다. 문제가 있으면 `<path>/index.html`과 끝 슬래시 canonical로 바꿉니다. 결과와 고른 것을 여기에 적고 이 항목을 닫습니다.
  - **어느 쪽이든**: URL 경로는 ASCII만 씁니다. 라우터가 고정 마디는 퍼센트 인코딩된 그대로 비교하고 파라미터만 디코딩하기 때문입니다(`crates/serge-router/src/lib.rs:414`, `:417`). 한글은 제목의 앵커 id에만 씁니다([콘텐츠 위젯과 head](01-dx-and-dsl.md)).
  - **맥락**: 호스트가 Cloudflare Pages이고 정본이 apex `hyperish.co`라는 것은 사이트의 결정입니다(아래 "상용 수준 폴리싱").
- **#6 · M5 릴리스의 버전** (제안, 2026-12-08). 색 프로퍼티가 `Color`에서 `StyleColor`로 바뀌는 깨지는 변경이 들어가므로 0.1.x 패치로는 낼 수 없습니다. `v0.2.0`은 패밀리 마일스톤에서 Phase 2를 뜻하므로(`hyperish/docs` `00-vision.md` 마일스톤 표, 아래 Phase 컷), 0.2.0으로 낼지와 Phase·버전의 대응을 사용자가 정합니다.
  - 그 표에서 `v0.2.0`은 Phase 2를 마친 버전이고, 프리릴리스가 아닌 Phase 버전은 패밀리 완료 기준을 채워야 붙입니다(`hyperish/docs` `05-development-rules.md` §5). 그래서 M5 릴리스를 0.2.0으로 내면 Phase 2를 마쳤다는 뜻이 됩니다. M5 단계는 [`05-implementation-plan.md` §5](05-implementation-plan.md#polish-site)에 있습니다.
- **#8 · 빌드에 들어가는 `MPL-2.0` 크레이트 `option-ext`** (2026-12-08 기록). `serge/native-system`이 쓰는 directories 6.0.0이 `dirs-sys` 0.5.0을 거쳐 `option-ext` 0.2.0(`MPL-2.0`)을 끌어와, macOS·Windows·Linux 빌드에 컴파일됩니다. 그 코드를 실제로 부르는 것은 Linux 경로(`dirs-sys`의 `xdg_user_dirs`)뿐입니다. 2026-11-26에 directories를 들일 때의 기록은 직접 의존성의 라이선스만 적었습니다. 수정하지 않는 외부 의존성이지만, `MPL-2.0`은 파일 단위 카피레프트라 패밀리 규칙이 외부 의존성에 요구하는 허용 라이선스가 아닙니다(`hyperish/docs` `05-development-rules.md` §7의 6번). 수정하지 않은 파일은 `MIT` 코드와 함께 배포할 수 있지만, 배포할 때 그 파일의 소스를 받을 수 있게 해야 합니다. 규칙의 예외로 기록하고 이대로 둘지, `directories`를 다른 크레이트나 직접 구현으로 바꿀지 사용자가 정합니다. 기록은 [선택형 네이티브 어댑터](02-architecture.md)에 있습니다.

## 결정됨

- **상용 수준 폴리싱의 기준과 순서** (확정, 2026-12-08): 사용자가 다음 목표를 "상용 수준 폴리싱"으로 정했습니다. 합격 기준은 아래 네 가지 앱을 실제로 만드는 것입니다.
  1. serge로 만든 hyperish.co: 문서, 이미지, SEO, 여러 페이지.
  2. 실시간 채팅: 목록, 실시간 갱신, 인증.
  3. 관리자 대시보드: 표, 폼, 모달.
  4. 실기기에서 도는 모바일 앱 하나.

  우선순위는 ① serge 위젯과 웹 기본기, ② orbic 운영, ③ 크로스플랫폼 확인, ④ DX 수치, ⑤ 안정성 정책과 영어 문서 순입니다. 자체 DB 저장 엔진은 만들지 않고, Postgres·SQLite 위에 반응형 데이터 계층을 둡니다(serge 밖의 결정).
  - **사이트의 결정 (맥락)**: 영어를 먼저 내고 한국어는 나중에 `/ko/` 아래에 둡니다. 호스트는 Cloudflare Pages이고, apex `hyperish.co`가 정본이며 `www`는 리다이렉트합니다. 공개 때는 분석을 두지 않습니다. 모두 계획이 추천한 기본값이고, "Start M0 with the recommended defaults?"에 사용자가 "Start M0"이라고 답해 받아들였습니다. 이것은 `hyperish/website`의 결정이며, serge에는 아래 "정적 호스트"와 #5의 맥락일 뿐입니다.
  - **serge에 걸린 것**: 같은 답으로 2026-12-07 `ThemeColor` 시제품에서 타입 계층만 다시 쓰기로 했습니다(아래 "스타일 모델"). 아래의 (제안, 2026-12-08) 기록들은 기준 1을 serge로 증명하는 계획([`05-implementation-plan.md` §5](05-implementation-plan.md#polish-site))의 설계 결정이며, 사용자가 하나씩 정한 것은 아닙니다.
- **스타일 모델: 테마와 무관한 웹 출력** (제안, 2026-12-08)
  - **결정**:
    - 테마 색은 토큰(`ThemeColor`, 역할 13개)이고, 웹에서는 `var(--serge-…)`로, 투명도는 `color-mix()`로 나갑니다.
    - 위젯 기본 스타일은 kind 클래스로 나가고, inline에는 `ui!`에서 덮어쓴 속성만 씁니다.
    - 변수 블록(라이트, `prefers-color-scheme: dark`, `[data-theme]`)과 기본 CSS는 빌드 때 해시한 `serge.css`로 만들어 head에 링크합니다. wasm 주입은 대비책으로만 남습니다.
    - 네이티브는 장면을 모을 때 토큰을 풉니다.

    그래서 SSR과 CSR의 출력이 테마와 상관없이 바이트까지 같고, JS 없는 정적 페이지도 OS의 라이트·다크를 따릅니다.
  - **이유**: 지금은 노드마다 해석한 inline style이 붙습니다(무조건 16개, 조건부 2개 선언, `crates/serge-style/src/lib.rs:326-374`). SSG는 언제나 라이트로 그리고(`crates/serge/src/lib.rs:272`), 기본 CSS는 wasm이 실행될 때 주입합니다(`crates/serge-web-dom/src/lib.rs:42-102`). 그래서 다크 OS의 방문자는 라이트 페이지를 보다가 wasm이 뜬 뒤 바뀌고, JS가 없으면 기본 CSS도 없습니다.
  - **고르지 않은 방식**:
    - inline style에 `var()`만 쓰기: 테마는 고치지만 크기, 모든 노드의 `display: flex`, `:hover`·`:focus-visible` 규칙을 못 쓰는 문제는 남습니다.
    - 2026-12-07 시제품의 방식(토큰을 마운트의 테마로 구체 색으로 풀고 하이드레이션 때 다시 칠함): 위의 깜빡임이 남습니다. 그 시제품에서는 타입 계층만 가져옵니다(확정, 2026-12-08, 위 "상용 수준 폴리싱").
  - **바뀌는 기록**:
    - 2026-11-25 "Phase 1 프로토타입 구현 규칙"의 템플릿 규칙에 여러 마디 경로(`ThemeColor::Muted`)를 Const로 굽는 규칙을 더합니다. `var()` 모델이 들어온 뒤에만 맞는 규칙입니다.
    - `00-overview.md` §1의 테마 시그널 약속 가운데 실행 중 전환은 다음 단계로 미룹니다.
    - `03-adapters-and-pipeline.md` §1.1이 골격 HTML을 런타임에 만드는 이유(스타일이 런타임 테마로 정해짐)는 없어집니다.
  - **구현하며 정한 것 (제안, 2026-12-14)**:
    - **앱 팔레트는 코드에 둡니다** (`SergeApp::palette`). 네이티브 창과 wasm이 실행 때 같은 값을 써야 하고, `serge.css`의 kind 규칙은 앱이 고정한 serge의 것이어야 합니다. 미리 빌드한 `hyve-serge`가 자기 serge로 만들면 다른 serge에 고정된 앱의 위젯과 어긋납니다. 그래서 빌더는 앱의 export 결과에서 `serge.css`를 받습니다(`03-adapters-and-pipeline.md` §3.3의 `stylesheet`). 서버 HTML이 있는 페이지(`static`·`hydrate`·SSR)는 늘 exporter(실행 파일이나 `serge::exporter!`)가 있어야 하므로 모두 링크를 가집니다. exporter가 없는 앱은 CSR뿐이라 wasm이 마운트 전에 주입해도 깜빡이지 않습니다. `Cargo.toml` 메타데이터에 두는 방식은, 네이티브가 읽으려면 매크로나 빌드 스크립트가 또 필요하고 빌더가 자기 serge로 CSS를 만들게 되어 고르지 않았습니다.
    - **SSR과 CSR의 같은 바이트**는 속성 순서(템플릿에 드는 것 먼저)와 반응 영역의 주석 표시까지 맞춘 것입니다. 서버만 쓰는 `data-serge-node`는 하이드레이션이 지우는 표시라 비교에서 뺍니다.
    - 웹의 위젯 기본 규칙은 `min-width: 0`입니다. 가로 배치 안의 긴 글이 부모를 넘지 않고 줄바꿈하게 해 375px에서 가로 스크롤을 막습니다. 네이티브 레이아웃은 taffy의 자동 최소 크기를 그대로 씁니다.
    - kind 기본값의 길이는 `rem`입니다(`Kind::base_props`, 크기 단계는 `serge::scale`). 웹에서는 독자의 글자 크기를 따르고, 네이티브의 1rem은 16 논리 픽셀이라 픽셀이 바뀌지 않습니다.
    - **레이아웃 IR 보강**: `wrap`, `basis`, `min_height`·`max_height`, `overflow`(`overflow_x`·`overflow_y`, 값은 `Visible`·`Hidden`·`Scroll`), `position`(`Relative`·`Absolute`·`Sticky`)과 inset(`inset`, `top`·`right`·`bottom`·`left`)을 더했습니다.
      - 모든 위젯의 기본값은 `Position::Relative`입니다(React Native의 Yoga와 같음). 그래서 `Absolute` 자식은 두 타깃 모두 부모의 padding 상자를 기준으로 놓입니다. 웹은 이것을 모든 위젯 클래스의 기본 규칙에 씁니다.
      - 네이티브 레이아웃은 taffy의 out-of-flow 상자를 그 부모가 배치하도록 compact 드라이버에 hoisting 목록을 두었습니다(upstream `TaffyView`와 같은 방식).
      - `overflow`가 `Visible`이 아닌 상자는 네이티브에서도 자식의 그리기와 hit-test를 padding 상자로 자릅니다. 웹처럼 한 축만 정해도 두 축을 자릅니다.
      - 네이티브에는 아직 상자 안 스크롤이 없습니다. 그래서 `Scroll`은 자르기만 하고, `Sticky`는 흐름 안에서 오프셋 없이 놓입니다.
      - 반응형은 내재적 레이아웃(줄바꿈, `basis`, 최소·최대, 퍼센트)으로만 만듭니다. 미디어 쿼리는 IR에 두지 않습니다. grid는 `Prose`의 표와 함께 미룹니다(아래 "`Prose`").
      - 같은 배치를 브라우저와 taffy가 375px에서 같은 상자로 내는지 검사합니다(`crates/serge/tests/support/layout.rs`).
  - **구현 상태**: M2에서 구현했습니다(2026-12-14, 공개 전). 색 프로퍼티의 값 타입이 바뀌는 깨지는 변경이고, 릴리스 버전은 #6에서 정합니다. 빌드한 플레이그라운드의 모든 페이지와 사이트 fixture(`apps/serge-site`) 정적 export의 모든 페이지는 JS를 끄고 Chrome에서 엽니다. wasm을 싣지 않는 `static` 페이지도 같습니다. 이때 OS의 라이트·다크를 따르는지, 375px에서 가로 스크롤과 끊긴 낱말이 없는지 봅니다. 하이드레이션하는 첫 페이지는 첫 프레임부터 색이 바뀌지 않는지도 봅니다. 그 페이지의 내비게이션이 여는 화면도 모두 375px에서 같은 검사를 합니다(`apps/serge-playground/tests/browser/static_theme.py`, CI의 브라우저 작업). 여러 마디 경로는 템플릿에 굽고, 제네릭 인자의 `T::X`는 웹 타깃이 복제본마다 구운 값과 비교해 다른 것만 적용합니다([여러 마디 경로](01-dx-and-dsl.md)). [테마 색](01-dx-and-dsl.md) · [프로퍼티 값](01-dx-and-dsl.md) · [스타일 모델과 골격](03-adapters-and-pipeline.md#style-model)
- **웹 에셋 매크로는 `web_asset!`** (확정, 2026-12-25, 사용자. 열린 결정 #7을 닫음)
  - **결정**: serge의 웹 에셋 매크로에 serge만의 이름을 줍니다. 경로는 선언한 크레이트의 `web/` 기준이고, 값은 프로덕션의 해시 URL과 이미지의 고유 크기를 가진 `WebAsset`입니다. `serge::prelude`가 내보냅니다.
  - **이유**: hyve에는 뜻이 다른 `hyve::asset!`이 있습니다(경로는 선언 패키지의 루트 기준, 값은 컴파일할 때 넣은 바이트). 두 prelude를 glob으로 함께 가져오는 것이 확정 예시(`01-dx-and-dsl.md` §1)라, 같은 이름을 둘 다 내보내면 쓰는 순간 모호하다는 컴파일 오류가 납니다. 패밀리 규칙도 이런 겹침을 막습니다(`hyperish/docs` `06-naming-conventions.md` §3).
  - **고르지 않은 방식**: `asset!` 하나가 타깃에 따라 다른 값을 내기. 이름은 하나로 끝나지만 한쪽 prelude에서만 내보낼 수 있습니다.
  - **대가**: 에셋을 가리키는 매크로가 패밀리에 둘입니다. [콘텐츠 위젯과 head](01-dx-and-dsl.md)
  - **구현 상태**: 구현했습니다(2026-12-25, 공개 전). 매크로는 `crates/serge-macros/src/asset.rs`, 해시와 크기는 `crates/serge-asset`, 번들에 없는 에셋을 찾는 검사는 `crates/serge-web-dev/src/production.rs`의 `check_assets`입니다.
- **서식 있는 글의 표현과, HTML 요소를 고르는 프로퍼티** (제안, 2026-12-25, M3)
  - **글자 노드**: 글자와 문장 안의 위젯이 섞인 위젯은 자식을 순서대로 갖고, 글자는 `serge-core`의 새 노드(`Node::Text`)입니다. 웹과 SSR에서는 요소 없는 텍스트 노드라 HTML이 커지지 않습니다. 하이드레이션은 섞인 위젯 안의 서버 텍스트 노드를 지우고 다시 만듭니다(HTML 파서가 이웃한 텍스트 노드를 합치고 빈 것을 없애 짝을 맞출 수 없음). M4의 `Prose`도 같은 노드를 씁니다.
    - 고르지 않은 방식: 글자마다 `<span>`을 만들기. 문서 페이지의 HTML과 하이드레이션할 요소가 크게 늘어납니다.
  - **요소를 고르는 값**: `role`·`level`·`variant`·`ordered`·`header`는 위젯을 만들 때 고정하고(`serge-core`의 `Form`), 두 웹 렌더러와 네이티브가 같은 표에서 요소·클래스·기본 스타일을 읽습니다. 시그널을 읽는 식은 컴파일 오류입니다.
    - 고르지 않은 방식: 시그널이 바뀔 때 요소를 새로 만들어 자식을 옮기기. 포커스와 스크롤을 잃고, 쓸 곳도 거의 없습니다. 필요하면 `if`로 씁니다.
  - **구현 상태**: 구현했습니다(2026-12-25, 공개 전). `Kind`·`Node`·`Attr`에 값이 늘고 `Kind::html`이 없어지는 깨지는 변경입니다. [콘텐츠 위젯과 head](01-dx-and-dsl.md)
- **접근성 이름과 역할을 모든 타깃에** (제안, 2026-12-08)
  - **결정**: 모든 위젯이 공통 프로퍼티 `label`과 `role`을 받고, 모든 타깃이 이를 씁니다. 랜드마크 역할(`Role::Main`, `Role::Navigation` 등)도 여기에 들어갑니다.
    - 웹과 SSR은 역할에 맞는 요소(`<main>`, `<nav>`)나 `role`·`aria-label` 속성을 씁니다. 역할 없는 `<div>`(ARIA의 `generic`)처럼 이름을 가질 수 없는 요소에는 `aria-label`을 쓰지 않고 개발 빌드가 경고합니다.
    - 네이티브는 AccessKit의 역할과 이름으로 넘깁니다.
    - `web::aria_label`·`web::role`은 HTML 속성을 그대로 쓰는 탈출구로 남습니다. 둘 다 쓰면 웹에서는 `web::` 값이 이깁니다.
  - **이유**: 데스크톱·iOS·Android의 AccessKit 트리에도 이름과 역할이 필요합니다. 기준 4의 모바일 앱도 화면 읽기 프로그램이 이 트리를 읽습니다.
  - **바뀌는 기록**: 2026-11-18~19 확정 기록 "`web::*`/`native::*` 네임스페이스 확정"에서 네임스페이스 규칙은 그대로입니다. 바뀌는 것은 `01-dx-and-dsl.md` §1이 `web::aria_label`을 웹 전용 시맨틱 속성으로 분류한 부분뿐입니다.
  - **고르지 않은 방식**: `web::` 속성을 더 늘리기(`aria_*`, `tabindex`). 웹에서만 동작해 네이티브와 갈라집니다.
  - **지금**: 위젯에 이름과 역할을 주는 공통 프로퍼티는 없고, 앱이 정하는 길은 웹의 `web::aria_label`·`web::role`입니다(`crates/serge-core/src/target_attrs.rs:24-31`). 예외는 외부 뷰포트의 `label`로, 웹과 SSR은 `role="img"`와 `aria-label`로(`crates/serge-web-dom/src/viewport.rs:38-40`, `crates/serge-web-ssr/src/render.rs:103-104`), 네이티브는 AccessKit 이름으로 씁니다. 네이티브의 역할은 위젯 종류로 정해지고, 이름은 위젯의 글자(`Text`는 값), 뷰포트의 `label`, 루트 창의 제목에서 옵니다(`crates/serge-native/src/accessibility.rs:17-38`, `:54-63`).
  - **구현 상태**: 구현했습니다(2026-12-25, 공개 전). 위 "지금"은 M3 앞의 모습입니다. [콘텐츠 위젯과 head](01-dx-and-dsl.md)
- **`Prose`: 이번 단계의 단일 UI 문법 원칙 예외** (제안, 2026-12-08)
  - **규칙**: 이번 단계에 더하는 새 위젯(`Heading`, `Image`, `Table`, `Disclosure` 등)은 웹과 SSR에서 완전하고, 네이티브에서는 1단계까지 갑니다. 1단계는 그려지고 AccessKit 역할이 있는 수준이며, 완전한 구현은 채팅·모바일 단계에서 합니다. 같은 `ui!` 트리가 모든 타깃에서 돈다는 단일 UI 문법 원칙(`00-overview.md` §1, `02-architecture.md` §2 "단일 반응성 및 UI 문법")을 지키기 위한 하한입니다.
  - **예외**: `serge-content`가 Markdown으로 만든 문서를 그리는 `Prose`는 이번 단계에서 웹과 SSR 전용입니다. 위 원칙의 예외입니다.
    - 이유: 문서 본문은 문단 안의 서식 있는 글자(strong·em·code·링크)와 목록, 코드 블록, 표입니다. 네이티브 창에서 이것을 제대로 그리려면 parley의 범위별 스타일과 링크 hit-test, taffy grid가 필요한데, 모두 채팅·대시보드·모바일 단계로 미뤘습니다. 이 단계의 사이트는 웹 전용 앱이라 네이티브 창에서 문서를 그릴 곳이 없습니다.
    - `Prose`와 문서 모델은 `serge-core`에 있어 모든 타깃에서 컴파일됩니다. Markdown을 그 모델로 바꾸는 `serge-content`만 네이티브 전용이고 wasm에 들어가지 않습니다(`02-architecture.md` §2). 예외는 네이티브 창의 렌더러에만 해당합니다. 네이티브 창은 문서 제목을 이름으로 단 빈 자리 상자를 그리고, 개발 빌드는 한 번 경고합니다.
  - **구현 상태**: 구현했습니다(2026-12-25, 공개 전). `Kind`·`Attr`·`AttrValue`에 값이 느는 깨지는 변경입니다. [Markdown 문서](01-dx-and-dsl.md#markdown)
  - **그리는 방식 (제안, 2026-12-25)**: `Prose`는 문서 모델을 M3의 위젯으로 바꿔 자식으로 둡니다(`Kind::Prose` 안의 제목·문단·목록·표). 두 웹 렌더러가 위젯을 이미 같은 바이트로 내고 하이드레이션하므로, 문서를 위한 렌더러가 따로 없고 문서 안의 링크도 `Link`처럼 동작합니다.
    - M3에 없던 종류 넷을 더합니다: `Quote`(`<blockquote>`), `Rule`(`<hr>`), `Strike`(`<del>`), `Break`(`<br>`). `Prose`만 만들고 `ui!`의 위젯으로는 아직 내지 않습니다.
    - 하이라이팅한 코드만 위젯이 아니라 `CodeBlock`의 속성 하나(`Attr::Tokens`)입니다. 토큰마다 위젯이면 요소마다 하이드레이션 표시가 붙어 코드가 많은 쪽이 몇 배 커집니다. 두 렌더러가 `serge-core`의 함수 하나가 만든 HTML을 씁니다.
    - 고르지 않은 방식: 문서 전체를 HTML 문자열로 만들어 넣기. 쪽은 작아지지만 링크 클릭·하이드레이션·이미지 경고를 문서용으로 다시 만들어야 합니다.
  - **끝나는 조건**: 네이티브가 문단 안의 서식(parley의 범위별 스타일), 링크 hit-test, 표의 열 맞춤(taffy grid)을 갖추면 예외를 없앱니다. M3의 서식 있는 텍스트 위젯은 네이티브 1단계에서 문단 하나를 한 스타일로 그리므로 이 조건을 채우지 않습니다. [콘텐츠 위젯과 head](01-dx-and-dsl.md)
- **라우트별 전달 방식** (제안, 2026-12-08)
  - **결정**: 라우트마다 전달 방식을 정합니다.
    - `static`: SSG HTML만 보내고 wasm 스크립트를 넣지 않습니다.
    - `hydrate`: SSG HTML을 보낸 뒤 wasm이 하이드레이션합니다.
    - `csr`: 클라이언트에서만 그립니다.
  - **사이트에서는**: 홈, 제품, 문서, 벤치마크, 404를 `static`으로, `/search`만 `hydrate`로 둡니다.
    - 그래서 문서 내용이 wasm에 들어가지 않습니다.
    - 하이드레이션이 서버 DOM과 제목을 덮는 문제가 정적 페이지에서는 생기지 않습니다.
    - 페이지 사이의 이동은 모두 브라우저 이동이라, 런타임의 스크롤·제목·포커스 처리가 필요 없습니다.
  - **`hydrate` 라우트에 필요한 것**:
    - head API가 클라이언트의 `document.title`을 맡아 `app.title`이 덮지 않게 합니다. Cargo `ssr` 목록의 패턴도 하이드레이션하므로 같습니다.
    - 클라이언트 라우터가 not-found 라우트와, 파라미터가 있는 `hydrate` 패턴의 나열한 경로를 압니다([§3.2](03-adapters-and-pipeline.md#route-delivery)).
    - CI가 export한 각 hydrate 페이지에서 하이드레이션 전과 뒤의 `#serge-root`와 `<title>`이 같은지 봅니다.
  - **라우트 나열**: 경로는 코드에서 나열하고, 파라미터가 있는 공개 라우트는 경로를 나열해야 합니다. `static`·`hydrate` 패턴은 나열한 경로만 내고, 지금처럼 패턴 자체를 `csr`로 함께 내지는 않습니다. `[package.metadata.serge]`의 `ssg`·`ssr` 목록(`03-adapters-and-pipeline.md` §3)은 덮어쓰기용으로 남습니다. `ssr`은 세 방식과 따로, orbic이 요청 때 렌더할 패턴입니다(코드에서 `static`으로 정한 패턴은 적을 수 없음, [§3.2](03-adapters-and-pipeline.md#route-delivery)).
  - **지금 (41dea66)**:
    - SSG 경로는 그 Cargo 목록뿐이고, 모든 SSG 페이지가 wasm을 부르는 같은 셸로 나가 하이드레이션합니다(`crates/serge-web-dev/src/production.rs:296-321`, `:436-445`, `crates/serge-web-dev/src/bundle.rs:39`).
    - 하이드레이션 뒤 제목은 `app.title`로 덮입니다(`crates/serge-web-dom/src/lib.rs:254`).
    - 클라이언트 라우터는 모르는 경로를 "No screen for {path}"로 바꿉니다(`crates/serge-router/src/lib.rs:562-565`).
  - **구현 상태**: 구현했습니다(2026-12-14). 선언은 `.static_route`·`.hydrate_route`·`.paths(..)`이고(`01-dx-and-dsl.md` "전달 방식과 경로 나열"), 클라이언트 라우터는 not-found 화면과 나열한 경로를 압니다. 위 "지금"은 41dea66의 모습입니다. 클라이언트의 제목도 head API가 맡습니다(2026-12-14, [페이지별 head](03-adapters-and-pipeline.md#page-head)). 하이드레이션 전후를 브라우저에서 비교하는 CI는 정적 export의 브라우저 시험과 함께 둡니다. [라우트별 전달 방식](03-adapters-and-pipeline.md#route-delivery)
- **정적 호스트: export 어댑터와 이전 에셋 예외** (제안, 2026-12-08)
  - **결정**: 검증된 번들을 plain 파일 폴더로 바꿔 쓰는 출력을 `serge-web-dev`에 둡니다.
    - 내보내는 것: 라우트마다 HTML, 해시 에셋(`assets/`), `404.html`, `public/`의 루트 파일, `sitemap.xml`, `robots.txt`, `_redirects`(301). 폴더의 자리는 `target/serge-site/<패키지>`입니다(제안, 2026-12-14).
    - `_headers`: 해시된 에셋은 immutable로, HTML과 `/pagefind/*`는 다시 확인하도록 캐시합니다. CSP는 serge-web-ssr의 상수 하나로 두고 orbic과 함께 씁니다. `*.pages.dev` 호스트에는 `X-Robots-Tag: noindex`를 붙입니다.
  - **번들 계약**: 바꾸지 않습니다. 외부 호환은 어댑터로 한다는 패밀리 규칙(`hyperish/docs` `00-vision.md`)에 맞습니다. 보호된 라우트와 SSR 라우트를 정적 HTML로 내지 않는 기존 검사(`crates/serge-web-dev/src/production.rs:300-304`)를 그대로 쓰고, 파라미터가 있는 `csr` 라우트는 정적 호스트가 서비스할 수 없으므로 거절합니다. 가드가 있는 라우트는 `csr`이어도 거절하고, `ssr` 라우트도 거절합니다. 정적 호스트는 HTML을 내기 전에 권한을 확인할 수 없고, 요청 때 렌더할 서버도 없기 때문입니다([정적 export](03-adapters-and-pipeline.md#static-export)의 "거절하는 라우트").
  - **예외**: 번들 v1은 새 배포 직전에 열린 페이지를 위해 현재와 직전 성공 번들의 해시 에셋을 함께 냅니다(`03-adapters-and-pipeline.md` §3 "마운트"). 정적 호스트에서는 배포 사이에 이전 에셋을 남기지 않습니다.
    - 정적 페이지는 wasm을 받지 않습니다. 배포 사이에 내용이 바뀐 lazy 이미지만 받지 못하고, 새로 고치면 됩니다.
    - `/search`처럼 하이드레이션하는 페이지는 새로 고치면 됩니다.
  - **바뀌는 기록**: 2026-11-17 "`orbic` 프로덕션 서빙 분리 확정"과 #2(2026-11-26)는 그대로입니다. 풀스택 앱의 프로덕션 서빙은 orbic이 맡고, 이 export는 공개 라우트만 있는 사이트를 위한 출력이 하나 더 생기는 것입니다.
  - **지금 (41dea66)**: 여러 페이지 SSG를 서비스하려면 orbic의 `SergeHost`가 필요합니다.
    - 페이지가 `pages/<buildId>/<n>.html`로만 나오고, URL 대응은 `serge-bundle.json`에만 있습니다.
    - `/`만 `index.html`로 복사합니다(`crates/serge-web-dev/src/production.rs:296-321`, `:471-480`).
  - **구현 상태**: 구현했습니다(2026-12-14). 폴더는 `target/serge-site/<패키지>`(`--site-out`으로 바꿈)이고, CSP 상수는 `serge-web-ssr`의 `CONTENT_SECURITY_POLICY`입니다. 위 "지금"은 41dea66의 모습입니다. orbic이 그 상수를 쓰는 것과 #5의 Pages fixture는 남았습니다. [정적 export](03-adapters-and-pipeline.md#static-export) · [번들 v1](03-adapters-and-pipeline.md#bundle-v1)
- **문서 코드의 하이라이터: syntect** (제안, 2026-12-08)
  - **결정**: `serge-content`는 빌드 때 syntect 5.3.0(MIT)으로 코드 블록을 하이라이팅합니다.
    - 설정은 `default-features = false, features = ["default-fancy"]`입니다. 정규식이 C 라이브러리 Oniguruma 대신 fancy-regex라 순수 Rust이고, C 도구 없이 빌드됩니다.
    - 실을 문법은 Rust, TOML, shell, TS/JS, JSON, SQL입니다.
    - 기본 묶음에 없는 TOML과 TypeScript 문법은 라이선스를 기록한 출처에서 가져옵니다. 모자라면 그 둘만 tree-sitter-highlight(MIT)로 처리합니다.
    - 하이라이팅 결과는 테마 토큰 클래스로 냅니다. `serge-content`는 네이티브 전용 빌드 도구라 syntect와 문법 데이터는 wasm에 들어가지 않습니다.
  - **고르지 않은 방식**: tree-sitter-highlight 0.27.2(MIT)를 주로 쓰기. 문법은 더 좋지만, 문법마다 C 소스를 빌드 때 컴파일하므로 C 컴파일러가 필요하고 첫 빌드가 느려집니다(첫 실행 시간은 추적하는 목표).
  - **Markdown**: pulldown-cmark 0.13.6(MIT)을 정확한 버전으로 고정해 쓰고, 첫 패치 때 소스를 들여옵니다(`hyperish/docs` `05-development-rules.md` §7의 8번). comrak은 BSD-2-Clause라 `MIT`를 고를 수 없어 포크할 수 없습니다(같은 절 1번).
  - **기록**: 라이선스는 2026-12-08에 crates.io와 GitHub에서 확인했습니다. 버전과 라이선스는 `02-architecture.md` §3 포크 표 아래의 "사이트와 문서 파이프라인의 포크·의존성"에 기록합니다(같은 절 6번).
  - **구현 상태**: 구현했습니다(2026-12-25, 공개 전, `crates/serge-content/src/highlight.rs`).
  - **바뀐 것 (제안, 2026-12-25)**: 피처는 `parsing`, `default-syntaxes`, `yaml-load`, `regex-fancy`만 켭니다. TOML과 TypeScript 문법은 가져오지 않고 직접 씁니다. `tree-sitter-highlight`는 쓰지 않습니다. 이유와 문법별 라이선스는 `02-architecture.md` "하이라이팅 문법"에 있습니다.
- **문서의 자리와 부르는 방법: `content/`와 `build.rs`** (제안, 2026-12-25)
  - **결정**: 앱의 `build.rs`가 `serge_content::build()`를 부르고, `serge::content!()`가 결과를 `&'static [Page]`로 넣습니다. [Markdown 문서](01-dx-and-dsl.md#markdown) · [이유와 고르지 않은 방식](02-architecture.md)
  - **앞 기록의 빈 곳을 채운 것**: 2026-12-08의 계획은 front matter의 이름만 정하고 `status`와 `allow_claims`의 뜻은 적지 않았습니다. `status`는 문서가 다루는 것의 단계(`alpha`·`preview`·`stable`)로, `allow_claims`는 앱이 정한 금지 문구의 문서별 예외로 정했습니다.
  - **구현 상태**: 구현했습니다(2026-12-25, 공개 전).
- **개발 서버의 `static` 페이지** (제안, 2026-12-25)
  - **결정**: 개발 빌드도 앱의 exporter를 돌리고, 개발 서버가 `static`·`hydrate` 페이지의 HTML을 서빙합니다. `static` 라우트가 있는 앱만 그렇게 합니다. 호스트용 라이브러리는 wasm과 한 번의 `cargo build`로 만듭니다. [개발 서버의 페이지](03-adapters-and-pipeline.md#dev-pages)
  - **고르지 않은 방식**:
    - 개발용 wasm에만 `static` 라우트를 남겨 브라우저가 그리기. export가 필요 없지만, 보는 것이 배포할 HTML이 아니고 `static` 페이지에서 없어야 할 wasm이 돕니다. 라우터의 동작도 개발과 프로덕션이 달라집니다.
    - exporter가 있는 앱을 모두 export하기. 규칙은 단순하지만 템플릿 앱의 첫 `hyve dev`가 쓰지 않을 네이티브 빌드를 기다립니다.
    - 라이브러리를 두 번째 `cargo build`로 만들기. 처음과 저장 때 모두 두 빌드의 시간을 더합니다. `apps/serge-site`에서 빈 폴더의 첫 빌드가 17.6초(한 번에 하면 12.8초), `.md` 저장 뒤의 빌드가 1.39초(한 번에 하면 0.79초)였습니다(2026-12-25, Apple M5 Pro, 번갈아 잰 가운데값).
  - **구현 상태**: 구현했습니다(2026-12-25, 공개 전).
- **정적 export의 링크 검사와 검색** (제안, 2026-12-25)
  - **결정**: export는 모든 `href`·`src`가 폴더의 파일이나 허용한 호스트로 풀릴 때만 끝납니다. 바깥 링크의 호스트 목록(`site.link_hosts`)은 적은 앱에만 적용합니다. 검색은 `site.search = true`로 켜고 Pagefind 1.6.0을 정확한 버전으로 씁니다. [정적 export](03-adapters-and-pipeline.md#static-export)
  - **고르지 않은 방식**: `link_hosts`가 없으면 바깥 링크를 모두 거절하기. 새 사이트의 첫 바깥 링크에서 빌드가 멈춥니다. 표시(`data-pagefind-body`)가 있으면 저절로 색인하기. 표시를 빠뜨리면 검색이 조용히 비므로 켜는 것을 명시하게 했습니다.
  - **구현 상태**: 구현했습니다(2026-12-25, 공개 전). wasm 예산은 brotli 11로 130,000바이트입니다(잰 값 약 114,000). 검색 화면의 스크립트는 앱(`apps/serge-site/src/search.rs`)에 있고 serge의 위젯이 아닙니다.
- **링크 활성화: 라우터가 맡는 클릭** (제안, 2026-12-08)
  - **결정**: 하이드레이션 뒤 라우터는 같은 출처이면서 클라이언트가 그리는 경로의 수정키 없는 왼쪽 클릭만 받습니다. 외부 주소, `mailto:`·`tel:`, `#` 조각이 있는 주소, `static` 경로와 클라이언트가 그리지 않는 경로는 브라우저에 맡깁니다. 네이티브는 `http`·`https` 주소를 OS의 기본 브라우저로 엽니다.
  - **바뀌는 기록**: 2026-12-02 [링크 대상](03-adapters-and-pipeline.md#link-href) 계약이 "수정키 없는 클릭은 하이드레이션 뒤 라우터가 처리하므로, 외부 주소로의 이동은 이 계약 밖"으로 둔 것을 바꿉니다. 같은 기록에서 네이티브가 `to`를 모두 라우터로 넘긴다는 부분도 바꿉니다(`http`·`https`는 OS 브라우저로). 아래 `href` 허용 목록은 그대로입니다.
  - **구현 상태**: 구현했습니다(2026-12-14). 41dea66까지는 `href`가 있는 링크의 Ctrl·Meta·Shift가 없는 왼쪽 클릭을 모두 라우터로 보내(Alt는 보지 않음) 외부 링크와 `#anchor`가 하이드레이션 뒤 깨졌습니다. 네이티브가 주소를 여는 데는 `webbrowser`를 씁니다(`02-architecture.md`의 데스크톱 의존성). [링크 활성화](03-adapters-and-pipeline.md#link-activation)
- **`Link`의 `href` 허용 목록(제안)** (2026-12-02): 외부 리뷰가 지적한 `javascript:` 링크를 고친 것이며, 사용자가 정한 것이 아닙니다. 웹의 `Link`는 스킴이 없는 값과 `http`·`https`·`mailto`·`tel`만 `href`로 내고, `javascript:`·`data:` 같은 그 밖의 스킴은 `href` 없이 그립니다. 스킴은 WHATWG URL 파서대로 읽고, SSR과 DOM이 같은 판정을 씁니다. [링크 대상](03-adapters-and-pipeline.md#link-href)
- **위젯 세대 정리와 에셋 참조 치환** (2026-11-30, 0.1.1의 제안대로 결정). 위젯 빌드는 현재·직전 세대를 남기고 10분 넘게 바뀌지 않은 옛 세대를 지웁니다. 프로덕션 빌드는 스크립트와 HTML의 꾸밈없는 상대 경로를 URL이 들어가는 자리에서만 해시 URL로 바꿉니다. [위젯](01-dx-and-dsl.md) · [에셋 참조 치환](03-adapters-and-pipeline.md)
- **#1 · 외부 뷰포트** (2026-11-26). 호스트가 소유한 디바이스와 프레임 타깃, CPU 픽셀 대체, 웹 캔버스의 수명·입력·색 형식을 정했습니다. [뷰포트 v1](03-adapters-and-pipeline.md#viewport-v1)
- **#2 · 프로덕션 서빙과 옵트인 웹뷰** (2026-11-26). 정적 번들 파일 형식과 라우트 우선순위, 취소 가능한 인프로세스 SSR 시그니처, 웹뷰 이벤트의 순서·중복·리로드 복구 조건을 확정했습니다. [번들 v1](03-adapters-and-pipeline.md#bundle-v1) · [SSR v1](03-adapters-and-pipeline.md#ssr-v1) · [웹뷰 v1](03-adapters-and-pipeline.md#webview-v1)

- **웹(DOM)과 네이티브(GPU+CPU 폴백) UI를 `serge` 단일 레포로 통합** (2026-11-18): `00-overview.md`
- **UI 뷰 마크업은 `ui!` proc macro DSL 5대 최소 문법으로 고정하고, 기능·라우트·가드 조립은 `serge::feature()` Rust 체이닝으로 고정** (2026-11-18 ~ 2026-11-19): `01-dx-and-dsl.md` (`orbic::component()`·`#[component]` 심볼 충돌 해소 및 `web::*`/`native::*` 네임스페이스 확정 포함)
- **Web 타깃(DOM 출력 + Leptos 파이프라인 + Ionic형 UI + CRA급 로컬 데브 서버) 및 `orbic` 프로덕션 서빙 분리 확정** (2026-11-17): `00-overview.md`, `03-adapters-and-pipeline.md`
- **Native 타깃(GPUI·`anomalyco/rune` 레퍼런스 기반 GPU + 필수 CPU 폴백, 데스크톱·iOS·Android 지원, 네이티브 UI 내 WebView 절대 금지 및 옵트인 `serge-adapter-webview` 분리) 확정** (2026-11-17 ~ 2026-11-18): `00-overview.md`, `02-architecture.md`
- **공용 스타일 IR(`serge-style`)과 네이티브 전용 레이아웃 솔버(`serge-native-layout`) 분리 및 iOS Dynamic Island·위젯의 정적 `ui!` → SwiftUI/Glance 코드젠 원칙 확정** (2026-11-19): `00-overview.md`, `02-architecture.md`, `03-adapters-and-pipeline.md`
- **crates.io 비충돌 고유명 `serge`(구 `lace`) 및 순수 `MIT` 라이선스 확정** (2026-11-19): 레포명·crates.io 패키지명·Rust 크레이트명을 `serge`로 1:1 일치
- **MIT 포크 스택(`tachys`·`taffy`·`wgpu`·`vello`·`vello_cpu`·`parley`+`swash`·`accesskit`, `winit` 외부 의존성 전용), 내부 코어 개조 방향 및 Phase 1~3 우선순위 컷 확정** (2026-11-19):
  - Phase 1(`v0.1.0`): `serge-core`·`serge-macros`(`ui!` 5대 문법)·`serge-style`·`serge-router` + Web DOM(`tachys`·`serge-web-dev`) + Desktop Native(`taffy`·`wgpu`·`vello_cpu` 폴백·`parley`/`swash`·`winit`) + `serge-adapter-client`(Tier 1 인프로세스 · Tier 3 원격 요청-응답)
  - Phase 2(`v0.2.0`): `serge-web-ssr`(SSR/SSG/SEO)·`serge-web-ionic`·`persistent_signal`·Desktop 멀티 윈도우/메뉴바/트레이/`AccessKit`·`serge-adapter-client` Tier 2 Shm IPC
  - Phase 3(`v0.3.0+`): iOS/Android 풀 HW·SW SDK + Dynamic Island/WidgetKit/Glance 코드젠 + 옵트인 `serge-adapter-webview` + `serge-adapter-client` 실시간 스트림(WebTransport·WS 폴백) (`02-architecture.md` §3)
  - (제안, 2026-12-08) 상용 수준 폴리싱의 hyperish.co 단계가 Phase 2 가운데 정적 export 어댑터와 페이지별 head(위 `serge-web-ssr`의 SSG·SEO)를 앞당깁니다([`05-implementation-plan.md` §5](05-implementation-plan.md#polish-site)). 나머지 Phase 2 범위는 그대로입니다. 새 크레이트 `serge-content`(`02-architecture.md` §1)도 이 단계(M4)에서 만들고, 이 단계의 릴리스에 들어갑니다. 그 단계의 릴리스 버전은 위 #6입니다.
- **시그널 표기를 단일 `Signal<T>`로 통일** (2026-11-24): `SyncSignal`·"이원화 시그널" 표기를 `hyve`가 확정한 단일 `Copy` 핸들 `Signal<T>`로 바로잡음. 스레드 모드는 `hyve-state` 내부 스토리지에서 갈림 (`00-overview.md` §1, §2, `03-adapters-and-pipeline.md` §2)
- **Phase 컷에 `serge-adapter-client` 배치** (2026-11-24): Phase 1의 `#[server]` 호출이 성립하도록 Tier 1 인프로세스와 Tier 3 원격 요청-응답을 Phase 1에, Tier 2 Shm IPC를 Phase 2에, 실시간 스트림(WebTransport·WS 폴백)을 `orbic-adapter-ws`와 같은 Phase 3에 배치(위 목록에 반영)
- **Dual-Rail 폴백에서도 고속 레일은 `hyve-serde` 바이너리 유지** (2026-11-24): WebTransport가 막혀 WS로 폴백해도 같은 바이너리 프레임을 운반하며, JSON은 표준 레일 전용 (`03-adapters-and-pipeline.md` §2)
- **포크 표 보정** (2026-11-24): `parley` 라이선스 기재, `raw-window-handle` 라이선스 표기 정정(`MIT OR Apache-2.0 OR Zlib`), 표의 버전은 확인 시점 스냅샷으로 취급 (`02-architecture.md` §3)
- **GPU → CPU 폴백 정책 확정** (2026-11-24): GPU 디바이스를 만들지 못하면 자동으로 CPU 렌더러로 전환. `HYPERISH_RENDER_BACKEND`로 `cpu` 또는 `gpu`를 명시할 수 있고, `gpu`를 명시했는데 실패하면 폴백하지 않고 오류. 헤드리스 테스트는 CPU 렌더러를 씀. 실행 중 디바이스를 잃었을 때의 전환은 **제안** (`03-adapters-and-pipeline.md` §1.2)
- **컴포넌트 인자 규칙 확정 및 확정 예시 정정** (2026-11-24): 인자의 출처를 주입(`Ctx<T>`), 라우트 파라미터, 부모가 넘기는 프로퍼티로 한정. 라우트 진입 컴포넌트가 출처 없는 `Signal<f32>`를 받던 예시를 제공된 스토어에서 꺼내 쓰도록 고치고, 필드를 메서드처럼 호출하던 `store.title()`을 `store.title.get()`으로 정정 (`01-dx-and-dsl.md` §1)
- **`ui!` 문법 세부 규칙 추가(제안)** (2026-11-24): 위젯 이름의 Rust 항목 해석과 컴파일 타임 진단, DSL이 해석하는 자리의 한정, 반응형 `if`/`for`와 필수 `key`, 비동기 핸들러의 실행·취소, 문법 오류의 유한 시간 진단 (`01-dx-and-dsl.md` §1)
- **외부 의존성 기록** (2026-11-24): 웹 바인딩(`wasm-bindgen` 계열)과 매크로용 크레이트, 네이티브 비동기 I/O의 `tokio`를 포크 표 아래에 기록 (`02-architecture.md` §3)
- **Phase 1 구현 계획 문서 추가** (2026-11-24): 작업 순서와 완료 기준을 `05-implementation-plan.md`에 둠
- **앱 루트와 조립 세부 추가(제안)** (2026-11-24): `SergeApp` 루트와 `.feature()` 중첩, 타깃 구분은 컴파일 타깃(`wasm32`이면 Web DOM), `web::*`·`native::*`의 타깃별 처리, 사용자 컴포넌트의 자식·이벤트·생략 가능한 인자, 라우트 파라미터의 `Path<T>`·`Query<T>`, 웹 `Canvas`의 2D 컨텍스트 경로 (`01-dx-and-dsl.md` §1)
- **`serge-adapter-client`의 Phase 1 범위 구체화(제안)** (2026-11-24): 인프로세스 전송을 트레이트로 받아 쓰는 것, 원격 전송의 기준 URL, 자격 증명 부착, 개발 서버의 API 프록시, `hyve-serge` 실행 파일 (`03-adapters-and-pipeline.md` §2.1)
- **폴백 정책의 우선순위 보충** (2026-11-24): 명시한 환경 변수가 헤드리스 테스트의 CPU 기본값보다 우선하고, 가상 디스플레이는 디바이스 생성 실패로 다룸 (`03-adapters-and-pipeline.md` §1.2)
- **Phase 1의 GPU 경로에서 `vello` 제외를 계획에 반영** (2026-11-24): Phase 컷과 포크 표대로 Phase 1은 `wgpu` 인스턴스 배칭이며 `vello` 편입은 그 뒤 (`05-implementation-plan.md` §2)
- **2차 점검 반영(제안)** (2026-11-24): Phase 1의 네이티브 `Bearer` 토큰 보관은 앱 책임으로 하고 OS 보안 저장소 연동은 Phase 2, 원격 전송의 레일 고정 설정 추가 (`03-adapters-and-pipeline.md` §2.1)
- **앱의 첫 화면, `.provide()`의 형태, 기능 스코프의 수명 결정 (옛 #3)** (2026-11-25): 시작 경로는 `/`이고 앱 루트의 `.start_path(..)`로 바꿉니다(웹은 주소창의 경로). `.provide(|| ..)`는 생성 클로저를 받아, 기능의 라우트에 처음 들어갈 때 그 기능의 앱 수명 소유자 아래에서 한 번 실행합니다. 기능 스코프는 그때 만들어 앱이 끝날 때 해제하므로, 기능을 벗어났다 돌아와도 그 상태가 남습니다. 화면마다의 뷰는 화면을 떠나면 해제됩니다(`01-dx-and-dsl.md` §1 앱 루트, `crates/serge-router`)
- **텍스트 보간의 포맷 지정 문법 결정 (옛 #4)** (2026-11-25): Rust `format!`과 같은 규칙입니다. `::`의 일부가 아닌 마지막 최상위 `:` 뒤가 포맷 지정이고(`"{exposure():.2}"`, `"{load() * 100.0:.0}%"`), `{{`·`}}`는 중괄호 문자입니다 (`crates/serge-macros`)
- **Phase 1 프로토타입 구현 규칙(제안)** (2026-11-25): 클로저 규칙, 프로퍼티 값의 고정/반응 구분과 리터럴 타입, `Align::*` 정렬 값, 사용자 컴포넌트의 타입 상태 빌더와 재생성, 키 있는 목록의 값 비교, 뷰 스코프와 취소, `sleep`, `FrameSource`, 헤드리스 하네스 (`01-dx-and-dsl.md` §1 구현 규칙). 앱 루트의 `.transport(..)`·`.layout(..)`·`location()` (`01-dx-and-dsl.md` §1 앱 루트)
- **Phase 1 착수 방식(확정의 실행 방식을 바꿈)** (2026-11-25): 포크 없이 베이스 크레이트를 정확한 버전으로 고정해 의존, `tachys`는 레퍼런스 전용, `swash` 대신 `vello_cpu`의 글리프 경로, `winit` 안정판 `0.30.13`, `softbuffer` 추가, `syn` 2, 새 크레이트 `serge-native`, 최소 Rust 버전 `1.94` (`02-architecture.md` §1, §3.1)
- **개발 서버와 원격 전송 세부(제안)** (2026-11-25): `api_proxy` URL 형식, `RemoteTransport` 설정과 폴백·취소, 네이티브 TLS의 신뢰 모델(운영체제 검증기, 고정 루트를 주면 그것만 신뢰, 검증 끄기 없음), 웹의 `credentials: include`, `hyve-core`의 락 없는 링을 감싼 `SharedRingBuf`(샘플은 POD, 2026-11-25에 뮤텍스 구현을 교체) (`03-adapters-and-pipeline.md` §2.1). 확정 예시의 `let mut liked`를 `let liked`로 정정(`toggle()`은 `&self`라 `mut`가 경고) (`01-dx-and-dsl.md` §1)
