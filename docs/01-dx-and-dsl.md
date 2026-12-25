# 01. DX 및 DSL 설계 (serge)

> 상태: 뷰 마크업 `ui!` 5대 최소 문법 · 기능 조립 `feature()` 체이닝 · `#[server]` 인라인 서버 함수 호출 · CRA급 데브 서버 내장은 **확정**, 추가 세부 속성은 **제안** · 기준일: 2026-11-25

`serge`의 DX 목표는 **웹(DOM)이든 네이티브(GPU/CPU, 데스크톱·iOS·Android)든 완전히 동일한 proc macro UI DSL(`ui!`)로 화면을 구축**하고, 기능·상태·라우트 조립은 `orbic::component()`와 대칭되는 `serge::feature()` Rust 체이닝으로 묶는 것입니다.

## 1. 표현 역할 고정 및 `ui!` 5대 최소 문법 규격 (확정, 2026-11-19)

- **뷰(UI 트리) 마크업은 `ui!` Proc Macro DSL로 고정**:
  1. **위젯 선언**: `Widget { prop: expr, ... Child1 { ... } Child2 { ... } }` (프로퍼티는 `,`로 구분, 자식은 블록 나열).
  2. **텍스트 리프 & 시그널 보간**: `Text { "Count: {count()}" }` (단일 포지셔널 포맷 문자열, 시그널 읽기는 `{sig()}` 함수 호출로 통일).
  3. **이벤트·콜백 화살표 통일**: 모든 이벤트/콜백은 `event(args) => { ... }` (비동기 핸들러는 `clicked => async move { ... }`)로 통일하며 `on_click: move |...|` 혼용을 금지합니다.
  4. **표준 Rust 제어문**: 조건·반복은 표준 Rust 문법 그대로 `if cond { ... } else { ... }`, `for item in list() { key: item.id, ... }`를 사용합니다.
  5. **타깃 전용 속성 네임스페이스**: 공통 위젯(`View`, `Stack`, `Card`, `Text`, `Button`, `Input`, `Canvas` 등) 위에 웹 전용은 `web::*`, 네이티브 전용은 `native::*`로 컴파일 타임 검증합니다. (제안, 2026-12-08) 접근성 이름과 역할은 타깃 전용이 아닙니다. 공통 프로퍼티 `label`·`role`이 모든 타깃에서 맡고, `web::aria_label`·`web::role`은 HTML 속성을 그대로 쓰는 탈출구로 남습니다(아래 "콘텐츠 위젯과 head"의 "접근성 이름과 역할", `04-open-questions.md`).
- **도메인·라우트·가드 조립은 `serge::feature()` 순수 Rust 체이닝으로 고정**:
  - `orbic::component()` 및 UI 뷰 `#[component]`와의 풀스택 심볼 충돌을 없애기 위해 프론트 기능 조립 빌더는 **`feature()` (`UiFeature`)**로 고정합니다(`.provide()`, `.wrap()`, `.route()`).
- **타깃 특화 기능 및 저수준 드로잉 탈출구**:
  - **Web 전용 확장**: DOM 속성(`web::class`, `web::id`)과 HTML에 그대로 쓰는 ARIA 속성(`web::aria_label`, `web::role`), History/Storage/DOM 이벤트, Ionic 웹 컴포넌트. (제안, 2026-12-08) 2026-11-19에는 이 자리에 "DOM 시맨틱 속성(`web::class`, `web::aria_label`)"이라고 적어 접근성 이름을 웹 전용으로 두었습니다. 네이티브의 AccessKit 트리에도 이름과 역할이 필요하므로, 그 의미는 공통 프로퍼티 `label`·`role`이 맡고 `web::` 쪽은 탈출구입니다.
  - **Native 전용 확장 및 커스텀 드로잉**: OS 창/메뉴 제어, 시스템 단축키, 그리고 크리에이티브 툴(뷰포트·타임라인·노드 에디터·히스토그램)에서 직접 GPU/CPU 패스를 발행하는 `Canvas` / `paint(bounds, ctx) => { ... }` 탈출구.

### 컴포넌트 인자 규칙 (확정, 2026-11-24)

`#[component]` 함수의 인자는 다음 세 출처 중 하나에서만 옵니다.

1. **주입**: `Ctx<T>`는 `feature().provide()`가 제공한 값입니다. 제공한 값은 그 기능과 하위 조립에서만 보이고, 조립 시점에 해석합니다.
2. **라우트 파라미터**: 라우트로 진입하는 컴포넌트는 경로·쿼리를 `hyve` 모델로 파싱한 값을 `Path<T>`와 `Query<T>`로 받습니다. 경로 자리표시자는 `.route("/projects/{id}", ...)`처럼 `{이름}`으로 쓰고 모델의 같은 이름 필드에 채웁니다(`orbic` 핸들러와 같은 타입, `hyve/docs/02-architecture.md` §2.4).
3. **프로퍼티**: 그 밖의 인자는 부모의 `ui!`가 넘깁니다.

`.route()`로 진입하는 컴포넌트는 앞의 두 가지만 받을 수 있습니다. 타입이 같다는 이유로 인자를 암묵적으로 만들거나 공유하지 않습니다.

### 문법 세부 규칙 (제안, 2026-11-24)

- **위젯 이름**: 스코프의 Rust 항목으로 해석합니다. 내장 위젯과 사용자의 `#[component]` 함수가 같은 방식으로 태그가 되고, 알 수 없는 위젯·프로퍼티·`web::*`/`native::*` 속성은 컴파일 타임 진단이 됩니다.
- **DSL이 해석하는 자리**: `"{expr}"` 보간과 `16px` 같은 단위 리터럴은 텍스트 리프와 프로퍼티 값 자리에서만 해석합니다. 이벤트 핸들러 본문과 제어문의 조건식은 수정 없이 그대로 Rust로 전달합니다.
- **조건과 반복**: `if`와 `for`는 반응형 영역입니다. 조건이나 목록이 의존하는 시그널이 바뀌면 그 영역만 갱신합니다. `for`의 `key`는 필수이며 빠지면 컴파일 타임 진단이 됩니다.
- **비동기 핸들러**: `=> async move { ... }`는 뷰 스코프에 묶인 작업으로 실행되어 UI 스레드를 막지 않고, 뷰가 언마운트되면 취소됩니다.
- **문법 오류**: 어떤 입력에서도 유한한 시간 안에 스팬이 붙은 진단으로 끝납니다.
  - **구현 세부 (제안, 2026-11-25)**: 오타 난 프로퍼티·이벤트·`web::` 속성은 컴파일러의 "비슷한 이름" 제안이 그대로 `ui!` 문법이 되도록(이벤트 `clicke =>` → `clicked =>`) 만듭니다. 타입이 안 맞는 값은 "이 프로퍼티는 `f32`를 받음", 자식을 받지 않는 위젯은 "자식을 받지 않음", 빠진 필수 프로퍼티는 그 이름, 모르는 단위는 지원 단위(`px`·`rem`·`%`)를 알려 줍니다. `2em`처럼 Rust 렉서가 먼저 거부하는 토큰은 렉서의 오류가 나갑니다.
- **프로퍼티가 아닌 인자**: 사용자 `#[component]`는 다음 규칙으로 호출부 문법을 받습니다.
  - 자식 블록: 이름이 `children`이고 타입이 `Element`인 인자. 없는 컴포넌트에 자식을 쓰면 진단입니다.
  - 이벤트: 타입이 `Callback<Args>`인 인자. 호출부에서는 `이름(args) => { ... }`로 넘깁니다.
  - 생략: `Option<T>` 인자는 생략할 수 있고, 그 밖의 프로퍼티가 빠지면 진단입니다.
  - 위치 텍스트 리프는 내장 텍스트 위젯(`Text` 등)에만 씁니다. 사용자 컴포넌트는 이름 있는 프로퍼티로 받습니다.
- **타깃 구분**: Web DOM과 Native는 Cargo 피처가 아니라 컴파일 타깃으로 갈립니다. `wasm32` 타깃이면 Web DOM, 그 밖이면 Native입니다. `web::*`와 `native::*` 속성은 두 타깃 모두에서 이름과 타입을 검증하고, 해당하지 않는 타깃에서는 코드를 내지 않습니다. 그래서 같은 화면 코드에 두 네임스페이스를 함께 써도 됩니다.
- **웹의 `Canvas`**: Phase 1의 Web DOM 타깃은 `paint(bounds, ctx)`의 `PaintCtx` 명령을 `<canvas>` 2D 컨텍스트에 그립니다. WebGPU 경로는 외부 GPU 텍스처 규격(`04-open-questions.md` #1)과 함께 정합니다.

### 앱 루트 (제안, 2026-11-24)

- `orbic`의 `OrbicApp`과 대칭으로, UI 앱의 루트는 `SergeApp`입니다. `SergeApp::new()`에 `.provide()`로 앱 스코프 값을, `.feature()`로 `UiFeature`를 등록하고 `.run()`으로 실행합니다. `UiFeature`도 `.feature()`로 하위 기능을 가질 수 있습니다.
- `.run()`은 컴파일 타깃에 따라 Web DOM에서는 문서에 마운트하고, Native에서는 창을 엽니다. 라우트가 없는 앱은 `.root(Component)`로 첫 화면을 지정합니다.
- 원격 호출에 쓸 전송은 앱 루트에서 `.provide()`로 제공합니다(`03-adapters-and-pipeline.md` §2, `hyve/docs/03-adapters-and-pipeline.md` §3.2).
- `RequireAuth`가 읽는 것은 `serge-router`가 정의하는 `AuthState`(인증 여부를 담은 시그널)입니다. 앱이 루트에서 `.provide()`로 제공하고 로그인·로그아웃 때 갱신합니다. 제공하지 않고 `RequireAuth`를 쓰면 조립 시점 오류입니다. 화면 가드는 진입을 막거나 이동시킬 뿐이며, 서버의 권한 검사를 대신하지 않습니다.
- **구현 세부 (제안, 2026-11-25)**: 전송은 타입으로 찾는 `.provide()` 대신 `.transport(Arc<dyn Transport>)`로 제공합니다(`hyve_api::provide_transport`와 같음). `.layout(|screen| ui! { .. })`는 모든 화면을 감싸는 틀(내비게이션 바 등)을 마운트 때 한 번 만들고, `location()`은 현재 주소를 추적되는 값으로 돌려줍니다. 조립 오류(라우트 중복, 잘못된 자리표시자, `AuthState` 없는 `RequireAuth`, 라우트도 `.root()`도 없음)는 `.assemble()`이 모아서 돌려주고 `.run()`은 그 목록으로 멈춥니다. 시작 경로·`.provide()`·기능 스코프 수명은 `04-open-questions.md` 결정 #3을 따릅니다.
- **not-found 화면 (제안, 2026-12-14)**: `.not_found(Component)`는 맞는 라우트가 없는 주소에 그릴 화면입니다. 클라이언트 라우터가 그 주소에 그것을 그리고, 서버 렌더와 export는 상태 404로 렌더합니다(`03-adapters-and-pipeline.md` §3.5). 앱 스코프에서 돌고 `.layout(..)` 안에 놓입니다. 두지 않으면 serge의 "Page not found" 화면이 그 자리에 섭니다(2026-12-08까지는 `No screen for {path}`).
- **전달 방식과 경로 나열 (제안, 2026-12-14)**: 라우트를 더하는 메서드가 전달 방식(`03-adapters-and-pipeline.md` §3.2)을 정합니다.
  - `.route(path, C)`는 지금처럼 `csr`이고, `.hydrate_route(path, C)`는 `hydrate`, `.static_route(path, C)`는 `static`입니다.
  - 파라미터가 있는 `static`·`hydrate` 라우트는 바로 뒤에 `.paths(|| [..])`로 경로를 나열합니다(`.static_route("/docs/{page}", Doc).paths(|| ["/docs/install"])`). 나열 함수는 빌드 때만 돌고 wasm 빌드에는 들어가지 않습니다. 라우트 없이 쓰거나 `csr` 라우트 뒤에 쓰면 조립 오류입니다.
  - wasm 빌드에서 `.static_route`와 `.static_not_found`는 컴포넌트를 받기만 하고 버리므로, 그 컴포넌트와 그것만 쓰는 코드는 wasm에 링크되지 않습니다.
  - not-found 화면도 같습니다. `.not_found(C)`는 `csr`, `.hydrate_not_found(C)`는 `hydrate`, `.static_not_found(C)`는 `static`입니다.
- **웹 전용 앱의 export (제안, 2026-12-14)**: 빌드가 페이지를 얻을 실행 파일이 없는 앱은 라이브러리에 `serge::exporter!(app);`(앱을 만드는 함수 이름)을 둡니다. 빌더가 그 라이브러리를 호스트용으로 빌드해 페이지를 export합니다(`03-adapters-and-pipeline.md` §3.3). 웹 빌드에 필요한 `crate-type = ["cdylib", "rlib"]` 그대로입니다. `[package.metadata.serge] export = "<실행 파일>"`도 지금처럼 씁니다.
  - 그 호스트 빌드가 창·GPU 스택을 끌어오지 않도록, `serge`의 네이티브 창·렌더러·헤드리스 테스트(`serge::desktop`, `serge::testing` 등)는 기본 켜짐 피처 `native`에 있습니다. 웹 전용 앱은 `serge = { version = "..", default-features = false }`로 씁니다. 그런 빌드에서 `.run()`을 네이티브로 실행하면 오류로 끝납니다.
  - export 중에 만든 파일은 `serge::export_asset(name, bytes)`로 내고, 돌려받은 URL(`/assets/<sha256>/<name>`)을 페이지에 씁니다. 빌드 밖(하이드레이션하는 브라우저, 네이티브 창)에서는 같은 URL만 계산합니다.

### 구현 규칙 (제안, 2026-11-25)

1차 프로토타입을 구현하며 정한 규칙입니다.

- **클로저 규칙**: `ui!`가 만드는 클로저(프로퍼티 식, 영역, 핸들러, `paint`)는 모두 `FnOnce + Clone`이고 실행할 때마다 새 복제본을 부릅니다. 캡처하는 값은 `Clone`이어야 하고(`Signal<T>`·`Ctx<T>`는 싼 핸들), 실행 사이에 남는 상태는 시그널에 둡니다. 두 자식 클로저가 같은 비`Copy` 값을 쓰면 Rust의 이동 규칙대로 먼저 복제합니다.
- **프로퍼티 값**: 리터럴, 단위 리터럴(`16px`, `1.5rem`, `50%`), 경로, 필드 접근, 부호 반전, 범위, 튜플·배열은 한 번 평가하는 고정 값이고, 그 밖의 식은 읽은 시그널이 바뀌면 다시 평가합니다. `{expr[:spec]}`가 든 문자열 리터럴은 다시 평가하는 `format!`입니다. 접미사 없는 숫자 리터럴은 프로퍼티의 타입을 따릅니다(`font_weight: 700`은 `u16`, `grow: 1.0`은 `f32`). `em` 단위는 없습니다. 고정 값 중 소스에 적힌 리터럴만으로 된 값(`16px`, `"Save"`, `true`, `0.0..=1.0`)은 그 자리에서 만든 모든 위젯에 같으므로 웹 타깃의 템플릿에 들어가고, 한 마디 경로와 필드 접근(`padding: gap`, `gap: store.gap`)은 지역 변수를 가리킬 수 있어 위젯마다 다를 수 있으므로 복제본마다 적용합니다.
  - **여러 마디 경로 (제안, 2026-12-08)**: `ThemeColor::Muted`, `Align::Center`처럼 마디가 둘 이상인 경로는 지역 변수일 수 없고 열거형 변형이나 상수 같은 항목을 가리키므로, 그 자리의 모든 위젯에 같습니다. 그래서 아래 "테마 색"의 `var()` 출력이 들어오면 리터럴처럼 템플릿에 굽습니다. 토큰을 테마마다 다른 구체 색으로 푸는 동안에는 구운 값이 한 테마에 묶이므로, 그 전에는 이 규칙을 바꾸지 않습니다.
    - 제네릭 컴포넌트 안의 `T::X`는 단형화마다 값이 다를 수 있는데 템플릿은 자리마다 하나이므로 굽지 않아야 합니다. 매크로가 이것을 가려내는 방법은 구현 때 정합니다.
      - **구현 (제안, 2026-12-14)**: 매크로는 `T`가 제네릭 인자인지 알 수 없어(타입은 매크로 뒤에 정해짐) `T::X`도 굽습니다. 대신 웹 타깃이 템플릿을 만들 때 구운 값을 자리마다 기억하고, 복제본마다 그 값과 자기 값을 비교해 다른 것만 적용합니다(`crates/serge-web-dom/src/lib.rs`의 `Baked`). 비교는 DOM 작업 없이 값끼리 하므로 싸고, 단형화가 달라도 위젯마다 맞는 값이 나옵니다. `Self::X`, `<T as Tr>::X`, 제네릭 인자가 붙은 경로(`Foo::<T>::X`)는 매크로가 알아보므로 굽지 않습니다.
    - 호출(`ThemeColor::Primary.with_alpha(0.1)`)은 "그 밖의 식"이라 굽지 않습니다. 자주 쓰는 옅은 색은 `const TINT: StyleColor = ThemeColor::Primary.with_alpha(0.1);`처럼 항목으로 두고, `background: theme::TINT`처럼 여러 마디 경로로 쓰면 템플릿에 들어갑니다. 한 마디(`background: TINT`)로 쓰면 지금처럼 복제본마다 적용합니다.
    - 매크로 호출 `web_asset!(..)`은 컴파일 때 정해지는 값이므로 고정 값으로 다루고 굽습니다(아래 "콘텐츠 위젯과 head"). 표준 매크로 `include_str!`·`concat!`·`env!`도 같습니다(제안, 2026-12-25).
    - **지금 코드 (M2, 2026-12-14)**: 리터럴과 여러 마디 경로를 굽고(`Const`, `crates/serge-macros/src/ui.rs`의 `is_item_path`), 한 마디 경로와 필드 접근은 복제본마다 적용합니다(`Lit`). `native::cursor`는 둘 다 받습니다. 위 네 매크로의 호출도 M3(2026-12-25)부터 고정 값으로 굽습니다(`is_compile_time_macro`).
- **정렬 값**: `align`·`justify`는 `Align::Center`처럼 씁니다. prelude는 문서 예시의 `v_stack`·`h_stack`만 소문자 상수로 내보냅니다(`start`·`end` 같은 소문자 상수는 그 prelude를 쓰는 파일의 `let start = ..`를 상수 패턴으로 바꿔 버림).
- **사용자 컴포넌트**: `#[component]`는 함수를 그대로 두고 같은 이름의 타입 상태(typestate) 빌더를 만듭니다. 필수 프로퍼티·이벤트가 빠지면 그 이름을 적은 컴파일 오류입니다. 컴포넌트 호출은 영역이라 프로퍼티 식이 읽은 시그널이 바뀌면 다시 만들어지고(지역 상태는 사라짐), 본문은 추적하지 않습니다.
- **키 있는 목록**: 같은 키의 항목은 값이 같으면 뷰를 유지한 채 옮기고, 값이 바뀌면 그 항목만 다시 만듭니다(항목 타입은 `Clone + PartialEq`). 같은 키가 두 번 나오면 서로 다른 항목으로 다룹니다.
- **뷰 스코프**: 뷰는 `hyve` `Scope`와 반응형 `Owner`의 짝입니다. 효과·핸들러·작업은 뷰의 스코프 안에서 실행되고, 뷰가 언마운트되면 그 아래의 작업과 `#[server]` 호출이 취소됩니다. `#[server]` 호출은 만들어질 때 스코프에서 전송을 찾습니다.
- **UI 작업**: `spawn(future)`는 현재 뷰에 묶인 작업, `sleep(duration)`은 두 타깃 공용 타이머입니다. 네이티브는 UI 스레드에서 작업을 폴링하되 `serge`의 `tokio` 런타임 문맥 안에서 폴링하므로 인프로세스 `#[server]` 핸들러가 I/O와 타이머를 쓸 수 있습니다.
- **`FrameSource`**: `paint` 안에서 읽은 프레임 소스(`SharedRingBuf` 등)가 바뀌면 다음 프레임에 그 캔버스만 다시 그립니다. 시그널을 샘플마다 바꾸지 않습니다.
- **`PaintCtx`**: 두 타깃 공용의 구체 타입 하나입니다. 예시의 `draw_histogram`·`draw_sparkline`은 앱이 정의하는 확장 트레이트입니다.
- **헤드리스 테스트**: `serge::testing::Headless`가 네이티브 런타임을 창 없이 돌리고(클릭·입력·키·슬라이더 시뮬레이션, 작업 실행), `CpuRenderer`가 그 장면을 픽셀로 그립니다. 웹은 `serge::testing::mount`로 실제 DOM에 마운트해 `wasm-bindgen-test`로 확인합니다.

### 테마 색 (제안, 2026-12-08)

화면은 테마의 색을 역할 이름으로 씁니다. 웹 출력은 테마와 무관하고, 어느 색을 쓸지는 브라우저가 CSS 변수로 정합니다. [`05-implementation-plan.md` §5](05-implementation-plan.md#polish-site)의 M2에서 구현했습니다(2026-12-14, 아래 "지금 코드"). 결정 기록은 `04-open-questions.md`의 "스타일 모델"에 있습니다.

- **값**: `color`·`background`·`border_color`는 `StyleColor`를 받습니다. 고정 색(`Color::hex(0x1f6feb)`, `Color::rgb(..)`, 앱의 `const` 색), 테마 색(`ThemeColor::Muted`), 옅은 테마 색(`ThemeColor::Primary.with_alpha(0.1)`)이 모두 이 값이 됩니다. 그래서 지금 쓰는 `Color::hex(..)`는 고치지 않아도 컴파일됩니다. prelude가 `ThemeColor`와 `StyleColor`를 내보냅니다.
- **역할**: `ThemeColor`는 13개입니다. `Background`(페이지 바탕), `Surface`(카드·입력 바탕), `SurfaceSubtle`(사이드바·표 머리 같은 옅은 면), `Text`(본문), `Muted`(보조 글자, 자리표시자), `Primary`(강조: 버튼, 링크), `OnPrimary`(강조 위의 글자), `Border`(테두리, 트랙), `Focus`(포커스 고리), `Danger`, `Success`, `Warning`, `CodeBackground`(코드 블록 바탕). CSS 변수 이름은 `--serge-` 뒤에 kebab-case로 붙입니다(`--serge-surface-subtle`, `--serge-on-primary`). `Theme`에도 같은 필드가 생깁니다.
- **웹**: 테마 색은 `var(--serge-muted)`로, 옅은 색은 `color-mix(in srgb, var(--serge-primary) 10%, transparent)`로 나갑니다. 투명도는 정수 퍼센트로 담아(`with_alpha(0.1)`은 10%) 웹과 네이티브가 같은 값을 씁니다(구현 세부, 2026-12-14).
  - 위젯 기본 스타일은 kind 클래스(`.serge-text` 등)의 규칙이 되고, 노드의 inline style에는 `ui!`에서 덮어쓴 속성만 씁니다.
  - 변수 블록(라이트, `@media (prefers-color-scheme: dark)`, `[data-theme]` 덮어쓰기)과 기본 CSS는 빌드 때 해시한 `serge.css`로 만들어 head에 링크합니다. wasm이 주입하는 것은 그 파일이 없을 때의 대비책으로만 남습니다.
  - 그래서 SSR과 CSR이 테마와 상관없이 같은 바이트를 내고, JS 없는 정적 페이지도 OS의 라이트·다크를 따르며, 처음 그릴 때 깜빡이지 않습니다.
- **네이티브**: 장면을 모을 때 창의 테마로 토큰을 구체 색으로 풉니다. 그래서 테마가 바뀌면 다시 그리기만 하면 됩니다. 테스트에서는 웹이 `serge::testing::mount_with_theme(..)`, 네이티브가 `Headless::with_theme(..)`로 테마를 정합니다.
- **앱 팔레트**: 앱은 두 테마의 값을 자기 브랜드 색으로 정할 수 있고, 빌드가 짝을 이루는 색(본문과 바탕, 강조 위의 글자와 강조 등)의 대비가 WCAG AA를 넘는지 확인합니다.
  - **API (구현 세부, 2026-12-14)**: `SergeApp::palette(Palette { light, dark })`입니다. 바꿀 역할만 적고 나머지는 기본 테마에서 가져옵니다(`Theme { primary: Color::hex(0x2f5bd3), ..Theme::LIGHT }`). 웹의 `serge.css`, 네이티브 창, 헤드리스 테스트가 모두 이 값을 씁니다.
  - **검사**: 짝은 `serge::CONTRAST_PAIRS`의 18개입니다. 본문·보조·강조·상태 색(`Danger`·`Success`·`Warning`)의 글자가 바탕(`Background`·`Surface`, 본문은 `SurfaceSubtle`·`CodeBackground`도)에 4.5:1, 강조 위의 글자(`OnPrimary`/`Primary`)가 4.5:1, 포커스 고리가 3:1(WCAG 2.1의 1.4.3과 1.4.11)입니다. 테두리는 선만으로 영역을 가르지 않으므로 검사하지 않습니다. 프로덕션 빌드는 앱의 export 결과에서 `serge.css`를 받는데(`03-adapters-and-pipeline.md` §3.3의 `stylesheet`), 이때 대비가 모자란 짝을 모두 적고 빌드가 실패합니다. 앱은 `Palette::contrast_issues()`로 테스트에서도 확인할 수 있습니다.
  - 기본 팔레트도 이 검사를 지납니다. 그래서 라이트 `Muted`를 `#6b7280`(바탕 위 4.43:1)에서 `#636a78`(4.98:1)로 바꿨습니다.
- **범위 밖**: 실행 중 테마를 바꾸는 토글 UI와 웹 폰트는 다음 단계입니다. `Canvas`의 `paint`는 `PaintCtx`가 테마를 모르므로 고정 색으로 그립니다.
- **호환성**: 색 프로퍼티의 값 타입과 공개된 `StyleProp`의 값이 `Color`에서 `StyleColor`로 바뀌므로 깨지는 변경입니다. 공개(M5) 전에 내는 릴리스에 들어가며, 그 버전은 아직 정하지 않았습니다(`04-open-questions.md` #6).
- **검토하고 고르지 않은 방식**:
  - 토큰을 마운트의 테마로 구체 색으로 풀고 하이드레이션 때 다시 칠하기(2026-12-07 시제품, 커밋하지 않음): SSG는 한 테마로만 그릴 수 있어, JS가 없거나 wasm이 뜨기 전에는 다크 OS에서도 라이트 페이지가 보이고 뜬 뒤에 바뀝니다. 노드마다 해석한 스타일을 붙이는 크기 문제도 남습니다. 그 시제품은 `var()`를 "고르지 않은 방식"으로 적었는데, 이유였던 "테마를 마운트 때 한 번만 고름", "셸에 변수가 없음", "옅은 색에 `color-mix()`가 필요함"은 위의 `serge.css`와 `color-mix()`로 없어집니다. 시제품에서는 타입 계층(`ThemeColor`·`StyleColor`, 프로퍼티 시그니처, prelude, `mount_with_theme`, `Headless::with_theme`)만 가져옵니다(확정, 2026-12-08).
  - 소문자 상수(`color: muted`): `text`·`primary`·`border`는 흔한 변수 이름이라, prelude에 넣으면 그 prelude를 쓰는 파일의 `let text = ..`가 상수 패턴이 됩니다(위 "정렬 값").
  - `Color`가 테마 색도 담게 바꾸기: `Color`는 `PaintCtx`와 장면 프리미티브가 쓰는 구체 RGBA라, 바꾸면 렌더러 전체가 테마를 알아야 합니다.
- **지금 코드 (M2, 2026-12-14)**:
  - `ThemeColor`(역할 13개)·`StyleColor`·`Theme`(같은 13개 필드)·`Palette`는 `crates/serge-style/src/theme.rs`에 있고, prelude가 `ThemeColor`·`StyleColor`와 크기 단계 `scale`을 내보냅니다(`crates/serge/src/lib.rs`).
  - 위젯 기본 스타일은 테마와 무관한 속성 목록(`Kind::base_props`, `crates/serge-core/src/element.rs`)이고, 웹에서는 `serge.css`의 kind 규칙, 네이티브에서는 해석한 `Style`의 시작값이 됩니다. 노드의 inline `style`에는 `ui!`에서 정한 속성만 들어갑니다(`Widget::style_css`).
  - `serge::testing::mount_with_theme`은 컨테이너에 그 테마의 변수를 두고(안쪽 마크업은 그대로), `Headless::with_theme`은 장면을 그 테마로 풉니다. 브라우저 테스트는 서버 렌더의 바이트(`crates/serge/tests/fixtures/parity.html`)와 기본·라이트·다크 마운트의 `innerHTML`이 같고, 하이드레이션이 `style`을 쓰지 않음을 봅니다(`crates/serge/tests/web.rs`, `crates/serge/tests/ssr.rs`).
  - 실행 중 테마 토글 UI와 웹 폰트는 없습니다(위 "범위 밖").

### 콘텐츠 위젯과 head (제안, 2026-12-08)

hyperish.co를 serge로 만들려고 더할 위젯과 페이지 head의 `ui!` 모양입니다([`05-implementation-plan.md` §5](05-implementation-plan.md#polish-site)의 M1·M3·M4). 웹 에셋 매크로의 이름은 `web_asset!`입니다(확정, 2026-12-25, `04-open-questions.md` #7). 서식 있는 글의 위젯 이름과 아래의 "만들 때 고정하는 프로퍼티"는 M3을 시작하며 정했습니다(제안, 2026-12-25).

새 위젯은 웹과 SSR에서 완전하고, 네이티브에서는 1단계까지 갑니다. 1단계는 그려지고 AccessKit 역할이 있는 수준이며, 완전한 네이티브 구현은 채팅·모바일 단계에서 합니다. 같은 `ui!` 트리가 모든 타깃에서 돈다는 단일 UI 문법 원칙(`02-architecture.md` §2 "단일 반응성 및 UI 문법")의 예외는 `Prose` 하나입니다(아래).

```rust
#[component]
pub fn InstallPage() -> Element {
    ui! {
        Head {
            title: "Install hyve",
            description: "Install the hyve CLI and create your first app.",
            og_image: "/og/docs.png",
        }
        SkipLink { to: "#content", "Skip to content" }
        View { role: Role::Main, web::id: "content", gap: 16px,
            Heading { level: 1, anchor: "install", "Install hyve" }
            Paragraph { variant: TextVariant::Lead, "One command installs the CLI." }
            Paragraph {
                "Run " Code { "hyve dev" } " and open the page, or read the "
                Link { to: "/docs/routing", "routing guide" } "."
            }
            CodeBlock { lang: "sh", "cargo install hyve" }
            List { ordered: true,
                ListItem { "Create a project." }
                ListItem { "Start " Code { "hyve dev" } "." }
            }
            Image {
                src: web_asset!("img/first-run.png"),
                alt: "The hyve dev screen after the first run",
            }
            Table { label: "Flags",
                TableHead { TableRow { TableCell { header: true, "Flag" } TableCell { header: true, "Meaning" } } }
                TableBody {
                    for flag in flags() { key: flag.name,
                        TableRow { TableCell { header: CellHeader::Row, "{flag.name}" } TableCell { "{flag.doc}" } }
                    }
                }
            }
            Disclosure { summary: "Other platforms",
                Paragraph { "Steps for Linux and Windows." }
            }
        }
    }
}
```

- **만들 때 고정하는 프로퍼티 (제안, 2026-12-25)**: `role`, `Heading`의 `level`, `variant`, `List`의 `ordered`, `TableCell`의 `header`는 HTML 요소나 클래스를 고르므로, 위젯을 만들 때 한 번 정하고 시그널을 따르지 않습니다.
  - 리터럴, 경로, 필드 접근만 받습니다(`level: 2`, `level: depth`, `role: Role::Main`). 그 밖의 식(`level: depth + 1`, `level: level()`)은 조용히 한 번만 읽지 않고 컴파일 오류이며, `ui!` 앞의 `let`으로 옮기라고 알려 줍니다. `native::cursor`와 같은 규칙입니다.
  - 상태에 따라 바꾸려면 `if`로 두 위젯을 씁니다.
  - 같은 자리에서 값이 다른 위젯이 나올 수 있으므로(`for`의 항목마다 다른 `level`), 웹 타깃은 템플릿을 자리와 이 값들의 짝마다 하나씩 둡니다.
- **접근성 이름과 역할**: 모든 위젯이 공통 프로퍼티 `label`(접근성 이름)과 `role`을 받습니다.
  - `role`은 `Role::Main`, `Navigation`, `Banner`, `ContentInfo`, `Complementary`, `Region`, `Article`, `List`, `ListItem`, `Status`, `Alert` 중 하나입니다.
  - 웹과 SSR은 `View`·`Stack`·`Card`에 역할에 맞는 요소를 씁니다: `<main>`, `<nav>`, `<header>`, `<footer>`, `<aside>`, `<section>`, `<article>`. `List`·`ListItem`·`Status`·`Alert`와 다른 위젯에 준 역할은 `role` 속성으로 씁니다. 목록에 `<ul>`을 쓰지 않는 것은 점과 들여쓰기가 따라오기 때문이고, 글머리가 있는 목록은 `List` 위젯입니다.
  - `label`은 그 요소의 역할이 이름을 허용할 때 `aria-label`이 됩니다. `role` 없는 `View`·`Stack`·`Card`·`Text`·`ProgressBar`와 뷰포트를 달지 않은 `Canvas`는 웹에서 역할 없는 `<div>`(ARIA의 `generic`)이고, `generic`은 이름을 가질 수 없습니다(WAI-ARIA 1.2 §5.2.8.6). `Paragraph`·`Strong`·`Em`·`Code`·`Span`·`CodeBlock`도 이름을 가질 수 없습니다. 이때 웹은 `aria-label`을 쓰지 않고 경고하므로, 이름이 필요한 묶음에는 `role`(`Role::Region` 등)을 함께 적습니다. 뷰포트를 단 `Canvas`는 렌더러가 `role="img"`를 붙이므로 여기에 들지 않습니다. `Checkbox`의 이름은 안쪽 `<input>`에, `Table`의 이름은 안쪽 `<table>`에 씁니다.
  - 네이티브는 AccessKit의 역할과 이름(`set_label`)으로 넘깁니다. `Status`와 `Alert`는 live 영역입니다.
  - `web::aria_label`·`web::role`은 HTML 속성을 그대로 쓰는 탈출구로 남습니다. 같은 위젯에 둘 다 쓰면 웹에서는 `web::` 값이 이기고, 네이티브는 `label`·`role`만 읽습니다.
- **`SkipLink`**: `SkipLink { to: "#content", "Skip to content" }`는 키보드 포커스를 받을 때만 보이는, 본문으로 건너뛰는 링크입니다. `to`는 본문의 `web::id`입니다. 네이티브 창은 이것을 그리지 않습니다(화면 읽기 프로그램이 랜드마크로 건너뜀).
- **`Heading`**: `Heading { level: 2, anchor: "install", "Install" }`.
  - `level`은 1~6이고 `<h1>`~`<h6>`이 됩니다. 빠지면 그 이름을 적은 컴파일 오류입니다. 범위를 벗어난 수는 가까운 끝으로 맞추고 경고합니다. 크기·굵기·줄 높이는 글자 스케일 토큰에서 옵니다.
  - `anchor`를 주면 그 값이 `id`가 되어 `#install`로 링크할 수 있습니다. 앵커 id에는 한글을 써도 됩니다. URL 경로는 ASCII만 씁니다(`04-open-questions.md` #5).
  - 네이티브 1단계: AccessKit `Heading`과 그 수준.
- **`variant`**: `Text`와 `Paragraph`가 받습니다. `TextVariant::Lead`, `Body`(기본), `Small`, `Caption`이 글자 스케일 토큰으로 갑니다. 값은 클래스 규칙이라, 같은 위젯에 쓴 `font_size` 같은 프로퍼티가 이깁니다.
- **줄 높이 (제안, 2026-12-25)**: 공통 스타일 프로퍼티 `line_height`(글자 크기의 배수)를 더합니다. 위젯의 기본은 지금처럼 1.25이고, `Paragraph`와 `ListItem`은 1.6입니다. 웹과 네이티브가 같은 값을 씁니다.
- **서식 있는 글 (제안, 2026-12-25)**: `Paragraph`(`<p>`), `List { ordered }`(`<ul>`·`<ol>`)와 `ListItem`(`<li>`), `CodeBlock { lang }`(`<pre><code class="language-…">`), 그리고 문장 안에 쓰는 `Strong`, `Em`, `Code`, `Span`, `Link`입니다. `Span`은 `if`·`for` 안의 글자나 색처럼 요소가 필요하지만 뜻은 없을 때 씁니다.
  - **글자와 위젯을 섞기**: `Paragraph`·`Heading`·`ListItem`·`TableCell`·`Strong`·`Em`·`Code`·`Span`·`Link`는 위치 텍스트를 여러 번, 문장 안에 쓰는 위젯과 섞어 받고, 적은 순서대로 냅니다. 글자 사이의 공백은 적은 그대로입니다(`"Run " Code { ".." } "."`). 위치 텍스트 하나뿐이면 지금의 `Text`와 같은 길을 가므로 비용도 같습니다.
  - `ListItem`과 `TableCell`은 다른 위젯(안쪽 `List`, `Image` 등)도 받습니다. `<p>`와 제목, 문장 안의 위젯에 블록 위젯을 넣으면 HTML 파서가 요소를 갈라놓으므로 경고합니다. 표의 부분을 잘못 겹쳐도(`TableHead`·`TableBody` 없이 `TableRow`) 같습니다.
  - `CodeBlock`은 위치 텍스트나 `code: include_str!("../examples/app.rs")`를 받고, 줄을 바꾸지 않고 가로로 스크롤합니다. 하이라이팅은 M4의 `serge-content`가 합니다.
  - 링크의 `href`와 클릭은 `Link`와 같은 규칙을 따릅니다(`03-adapters-and-pipeline.md` §1.1의 링크 대상과 링크 활성화).
  - 네이티브 1단계: 이어진 글자와 문장 안의 위젯을 한 스타일의 글로 그리고(문단 안의 서식은 그리지 않음), 링크는 AccessKit의 링크로 노출하며 Tab과 Enter로도 엽니다. 글자 없이 홀로 있는 링크는 지금의 `Link`처럼 누를 수 있습니다. 이미지나 카드를 감싼 링크는 그 안의 글(이미지는 `alt`)로 그립니다. parley의 범위별 스타일과 문단 속 링크의 hit-test는 채팅·모바일 단계입니다. 그래서 `04-open-questions.md` "`Prose`"의 끝나는 조건(네이티브의 문단 안 서식, 링크 hit-test, 표의 grid)은 이것으로 채워지지 않습니다.
- **`Image`**: `Image { src: web_asset!(..), alt: "..", fit: Fit::Cover, loading: Loading::Lazy, priority: true }`.
  - `src`와 `alt`는 필수이고, 빠지면 그 이름을 적은 컴파일 오류입니다. 장식 이미지는 `alt: ""`로 적습니다.
  - 고유 크기는 `web_asset!`이 컴파일 때 읽어 HTML의 `width`·`height` 속성이 되고, 화면 크기는 공통 프로퍼티 `width`·`height`로 바꿉니다. 부모보다 넓어지지 않고, 비율을 지킵니다. `src`에는 URL 문자열도 쓸 수 있고(`public/`의 파일, 다른 출처), 이때는 `WebAsset::new("/og.png").with_size(1200, 630)`으로 크기를 줍니다. 크기를 모르면 그림이 늦게 오며 화면이 밀리므로 경고합니다.
  - `fit`은 `Fit::Fill`(기본)·`Fit::Cover`·`Fit::Contain`, `loading`은 `Loading::Lazy`(기본)·`Loading::Eager`입니다. `priority: true`는 화면 첫머리의 가장 큰 이미지에 쓰며, 바로 불러오고 `fetchpriority="high"`를 붙입니다.
  - 웹과 SSR: `<img src width height alt loading decoding="async">`. 테마를 따라야 하는 도표는 인라인 SVG나 라이트·다크 두 벌로 둡니다.
  - 네이티브 1단계: 고유 크기의 자리 상자를 그리고, `alt`를 AccessKit `Image`의 이름으로 붙입니다. `alt: ""`인 이미지는 AccessKit 트리에서 숨깁니다.
- **`web_asset!`** (이름과 `web/` 기준 경로는 확정, 2026-12-25): `web_asset!("img/hero.png")`는 그 크레이트의 `web/` 아래 파일을 가리키는 `WebAsset`입니다. 프로덕션의 해시 URL(`/assets/<sha256>/hero.png`)과, 이미지면 고유 크기를 가집니다. 문자열을 받는 자리(`og_image`, `Link`의 `to`)에 쓰면 URL이 됩니다.
  - 없는 파일, `web/` 밖을 가리키는 경로, 크기를 읽을 수 없는 이미지는 컴파일 오류입니다. 파일이 바뀌면 그 코드를 다시 컴파일하고, 파일의 바이트는 바이너리에 들어가지 않습니다. `ui!`는 이것을 고정 값으로 다룹니다(위 "여러 마디 경로").
  - 빌더가 고쳐 쓰지 않는 파일에만 씁니다. 빌더는 CSS·JS·매니페스트 안의 참조를 해시 URL로 바꾼 뒤 그 바이트로 해시를 내므로(`crates/serge-web-dev/src/production.rs`의 `Assets::write`), 그런 파일과 HTML은 컴파일 오류입니다. 에셋 URL의 이름은 ASCII 글자·숫자와 `._~-`여야 합니다.
  - 빌더는 앱의 `web/`만 싣습니다. 다른 크레이트의 `web/`를 가리키면 그 파일이 번들에 없으므로, 프로덕션 빌드는 export한 페이지와 wasm에 있는 `/assets/<sha256>/…` 가운데 번들에 없는 것을 찾아 실패합니다.
  - 개발 서버는 같은 URL을 `web/`의 파일로 풉니다. 이름이 같고 해시가 맞는 파일을 냅니다.
  - `hyve::asset!`은 선언 패키지의 파일을 바이트로 넣는 다른 매크로입니다.
- **`Table`**: `Table`·`TableHead`·`TableBody`·`TableRow`·`TableCell { header }`(위 예시).
  - `header: true`나 `CellHeader::Column`은 `<th scope="col">`, `CellHeader::Row`는 `<th scope="row">`, 없으면 `<td>`입니다.
  - 웹과 SSR은 `<table>`·`<thead>`·`<tbody>`·`<tr>`이고, 좁은 화면에서는 가로로 스크롤하는 감싸개 안에 넣어 페이지 폭을 넘지 않습니다. 감싸개와 `CodeBlock`의 `<pre>`는 키보드로 스크롤할 수 있게 `tabindex="0"`입니다.
  - 네이티브 1단계: 행마다 같은 폭의 칸을 나눈 flex 행으로 그리고, AccessKit의 표 역할을 붙입니다. 내용에 맞춘 열 폭은 taffy grid와 함께 옵니다.
  - `Row`라는 이름은 플랫폼 위젯의 정적 `ui!`가 이미 레이아웃으로 쓰므로(`crates/serge-widget-codegen/src/parse.rs:210`) 표에는 쓰지 않습니다.
- **`Disclosure`**: `Disclosure { summary: "..", open: false, Paragraph { ".." } }`. `summary`는 늘 보이는 머리글이고(빠지면 컴파일 오류), 자식 블록은 펼쳤을 때 보이는 내용입니다.
  - `open`은 처음 상태입니다(기본 `false`). 시그널을 읽는 식이면 그 시그널이 바뀔 때 다시 맞춥니다. 하이드레이션은 `open`을 다시 쓰지 않으므로, 그 전에 사용자가 연 것은 열린 채로 남습니다.
  - 웹과 SSR은 `<details>`/`<summary>`라 JS 없이도 열고 닫힙니다. 좁은 화면의 헤더 메뉴와 문서 사이드바에 씁니다.
  - 네이티브 1단계: 머리글을 누르거나 Enter·Space로 접고 펼치는 컨테이너. 접을 때 안쪽에 있던 포커스는 머리글로 옮깁니다.
- **지금 코드 (M3, 2026-12-25)**: 이 절에서 `Prose`를 뺀 위젯과 `web_asset!`을 구현했습니다(공개 전).
  - 위젯의 `ui!` 모양은 `crates/serge-core/src/widgets/content.rs`, 만들 때 고정하는 값은 `form.rs`의 `Form`, HTML 요소·속성·이름의 자리는 `shape.rs`의 표 하나입니다. SSR과 DOM이 그 표를 함께 읽어 같은 바이트를 냅니다(`crates/serge/tests/fixtures/content.html`을 두 쪽이 검사).
  - 경고는 같은 글을 한 번만 냅니다. SSR과 빌드는 표준 오류에, 브라우저는 디버그 빌드의 콘솔에 씁니다. 릴리스 wasm에는 경고의 글이 들어가지 않습니다.
  - 네이티브의 그리기와 AccessKit 트리는 `crates/serge/tests/content.rs`가 검사합니다. 사이트 fixture(`apps/serge-site`)의 문서 페이지는 이 위젯으로 쓰고, JS를 끈 Chrome에서 라이트·다크와 375px을 봅니다.
  - `web_asset!`은 EXIF로 돌려진 JPEG의 너비와 높이를 바꿔 읽습니다(브라우저가 그리는 모양). `ico`와 글꼴·PDF 같은 파일은 크기 없이 URL만 가집니다.
- **`Prose`**: `Prose { doc: page.body }`. 빌드 때만 도는 `serge-content`(네이티브 전용 크레이트, wasm에 들어가지 않음)가 Markdown과 TOML front matter로 만든 타입 있는 문서(`serge-core`의 문서 모델)를 그립니다.
  - 웹과 SSR은 문단(`<p>` 안의 strong·em·code·a), 목록, `<pre><code>`, 표, 이미지, 앵커가 있는 제목을 냅니다. 코드 블록은 빌드 때 하이라이팅한 토큰을 테마 토큰 클래스로 냅니다.
  - 이번 단계에서는 웹과 SSR 전용입니다. `Prose`와 문서 모델은 `serge-core`에 있어 모든 타깃에서 컴파일되고(`02-architecture.md` §2의 `serge-content`), 예외는 네이티브 창의 렌더러에만 해당합니다. 네이티브 창은 문서 제목을 이름으로 단 빈 자리 상자를 그리고, 개발 빌드는 한 번 경고합니다. 결정 기록은 `04-open-questions.md`에 있습니다.
  - 문서 파일을 앱에 넣는 길과 Markdown의 규칙은 아래 ["Markdown 문서"](#markdown)에 있습니다(제안, 2026-12-25).
- **`web::data_*` (제안, 2026-12-25)**: `web::data_pagefind_body: ""`는 `data-pagefind-body=""`입니다. 이름의 `_`는 `-`가 되고(`web::aria_label`과 같음), 값은 다른 `web::` 속성처럼 시그널을 읽을 수 있습니다. 이름은 `ui!`가 컴파일할 때 정해지고, `data-serge-*`는 serge가 쓰므로 컴파일 오류입니다.
- **JavaScript가 없을 때 (제안, 2026-12-25)**: `web::class: "serge-no-script"`를 단 위젯은 스크립트가 꺼진 브라우저에서만 보이고, `web::class: "serge-script-only"`를 단 위젯은 스크립트가 켜진 브라우저에서만 보입니다. `serge.css`의 `@media (scripting: ..)` 규칙이라 HTML은 언제나 같고 하이드레이션도 그대로입니다. 이 미디어 기능을 모르는 브라우저에서는 둘 다 보입니다. `<noscript>`는 스크립트가 켜졌을 때와 꺼졌을 때 파서가 내용을 다르게 읽어(글자 하나, 요소들) 서버와 클라이언트의 트리가 달라지므로 쓰지 않습니다.
- **head**: `Head { .. }`는 본문에 아무것도 그리지 않고 페이지의 `<head>`를 채웁니다. `00-overview.md` §1의 컴포넌트 내 `<Title>`, `<Meta>`, OpenGraph 선언을 이 노드 하나로 씁니다.
  - 항목: `title`, `description`, `canonical`, `og_*`(제목·설명·이미지), `twitter_card`, `json_ld`, `icons`, `theme_color`, `noindex`. `og_image`는 `public/`에 둔 정적 이미지의 경로입니다(공개 때는 페이지 종류별로 손으로 만든 이미지).
  - `canonical`은 적지 않으면 사이트 origin(`[package.metadata.serge] site = { origin = "https://hyperish.co" }`)과 라우트 경로로 만듭니다. `json_ld`는 직렬화한 JSON의 `<`를 모두 `\u003c`로 바꿔 `<script type="application/ld+json">`에 넣습니다(`03-adapters-and-pipeline.md` §3.4).
  - 같은 항목이 여럿이면 트리 순서로 마지막 값을 씁니다. 그래서 `.layout(..)`이 `{screen}` 앞에 둔 `Head`는 기본값이 되고, 화면의 `Head`가 그것을 덮습니다.
  - SSR·SSG는 이것을 `<head>`에 씁니다. 하이드레이션하는 라우트에서는 클라이언트의 `document.title`도 이 값을 따르고, `app.title`이 덮지 않습니다. 네이티브는 아무것도 하지 않습니다.
  - `redirect_from: ["/old-path"]`(제안, 2026-12-14): 이 페이지로 301 리다이렉트할 옛 경로입니다. 여러 `Head`의 목록을 모두 씁니다. 문서 front matter의 `redirect_from`(M4)도 이 값으로 들어옵니다(`03-adapters-and-pipeline.md` §3.3).
  - 지금 (2026-12-14): 구현했습니다. `Head`와 `Icon`(`Icon::new("/favicon.svg").media_type("image/svg+xml")`, `Icon::apple_touch(..)`)은 prelude에 있고, `icons`는 `Vec<Icon>`, `json_ld`는 직렬화한 JSON 문자열입니다(`crates/serge-core/src/head.rs`). `og_title`·`og_description`을 적지 않으면 `og:title`·`og:description`은 제목과 설명을 씁니다. `Head`는 자기 영역에서 만들어지므로 시그널을 읽는 값이 바뀌면 다시 보고합니다. 브라우저에서는 마운트된 `Head` 가운데 제목을 정한 마지막 것이 `document.title`이고, 그것이 없어지면 앞의 것, 아무것도 없으면 `app.title`입니다. 그래서 레이아웃의 `Head`가 시그널 때문에 다시 만들어지면 그 순간에는 화면의 제목을 덮습니다. 2026-12-08에는 모든 페이지의 `<title>`이 패키지 이름이었고 하이드레이션 뒤 `app.title`로 덮였습니다.

<a id="markdown"></a>

### Markdown 문서 (제안, 2026-12-25)

앱 패키지의 `content/` 폴더에 둔 Markdown 파일이 문서 페이지가 됩니다. 앱의 `build.rs`가 `serge-content`를 부르고, 라이브러리는 그 결과를 정적 데이터로 넣습니다. `serge-content`는 빌드 의존성이라 앱의 프로그램에도 wasm에도 링크되지 않습니다.

```toml
[build-dependencies]
serge-content = "…"
```

```rust
// build.rs
fn main() {
    serge_content::build();
}
```

```rust
use serge::content::Page;

/// `content/` 아래의 모든 문서, 경로 순서.
pub static PAGES: &[Page] = serge::content!();

#[component]
fn Doc(page: Path<String>) -> Element {
    let path = format!("/docs/{}", page.as_str());
    let page = PAGES.iter().find(|p| p.path == path).expect("a listed page");
    ui! {
        Head { title: page.title, description: page.description, redirect_from: page.redirect_from }
        View { web::data_pagefind_body: "",
            Heading { level: 1, "{page.title}" }
            Prose { doc: page.body }
        }
    }
}

// .static_route("/docs/{page}", Doc).paths(|| PAGES.iter().map(|p| p.path))
```

- **데이터의 모양**: `Page`와 문서 모델(`Document`, `Block`, `Inline`, `Token`)은 `serge_core::content`에 있고, 모두 `&'static` 데이터를 가리키는 `Copy` 값입니다. 그래서 `ui!`의 어느 클로저에서도 복제 없이 씁니다. `serge-content`는 이 값을 만드는 Rust 식을 `OUT_DIR`에 쓰고 `serge::content!()`가 그것을 넣으므로, 읽을 때 해석하는 비용이 없고 모델과 어긋난 데이터는 컴파일되지 않습니다. 쓰지 않는 문서는 링커가 뺍니다: `static` 라우트만 읽는 문서는 wasm에 없습니다.
- **주소**: `content/docs/install.md`는 `/docs/install`, `content/docs/index.md`는 `/docs`입니다. 폴더를 다른 주소에 두려면 `serge_content::Content::new().mount("en", "/").mount("ko", "/ko").build()`로 적습니다. 그러면 `content/en/docs/install.md`가 `/docs/install`입니다. 주소의 마디는 정적 export와 같이 ASCII 영숫자와 `-._~`입니다(`03-adapters-and-pipeline.md` §3.6).
- **front matter**: 파일은 `+++` 줄 사이의 TOML로 시작합니다. `hyve-parser`가 읽으므로 날짜도 문자열로 적습니다. 모르는 키는 오류이고 비슷한 이름을 알려 줍니다.

  | 키 | 값 |
  |---|---|
  | `title` | 필수. 1~60자. 페이지의 제목이고 본문에는 1단계 제목을 쓰지 않습니다. |
  | `description` | 필수. 50~160자. |
  | `status` | `"alpha"`, `"preview"`, `"stable"`. 문서가 다루는 것의 단계이고 앱이 배지로 보입니다. |
  | `updated` | `"2026-12-25"` 꼴의 실제 날짜. |
  | `translation_of` | 원문 페이지의 주소. 그 문서가 있어야 하고, 자신이나 다른 번역일 수 없습니다. |
  | `allow_claims` | 이 문서에서 허용할 금지 문구(아래). |
  | `redirect_from` | 이 페이지로 301할 옛 경로. `Head { redirect_from }`으로 넘깁니다. |

- **본문**: 제목(2~6단계), 문단, 강조, 취소선, 링크, 이미지, 목록, 인용, 표(열 정렬 포함), 구분선, 줄바꿈, 코드를 씁니다. 모델에 담지 못하는 것은 조용히 빠지지 않고 오류가 됩니다: HTML, 각주, 할 일 목록, 1단계 제목, 건너뛴 제목 단계, 정의가 없는 참조 링크.
- **제목의 앵커**: 제목 글자를 소문자로 바꾸고 빈칸을 `-`로, 글자·숫자·`-`·`_`가 아닌 것은 뺍니다. 한글은 그대로 둡니다. 같은 이름이 또 나오면 `-1`, `-2`를 붙입니다. `## 설치 {#install}`로 직접 정할 수 있고, 직접 정한 이름이 겹치면 오류입니다. 목차는 `page.toc`입니다(단계, 앵커, 글).
- **링크**: 다른 문서는 파일로 가리킵니다(`[설치](install.md#linux)`). 그 문서의 주소로 바뀌고, 파일이나 앵커가 없으면 오류입니다. `/`로 시작하는 주소와 바깥 주소는 그대로 두고 export 뒤에 확인합니다(`03-adapters-and-pipeline.md` §3.6 "링크 검사"). `link_href`가 허용하지 않는 주소는 오류입니다.
- **이미지**: `alt`가 비면 오류입니다. `.md`에서 본 상대 경로의 파일은 `web/content/` 아래로 복사되어 `web_asset!`과 같은 해시 주소와 크기를 받습니다. `/logo.png`는 `public/`의 파일이고 크기를 읽습니다. 다른 호스트의 이미지는 CSP(`img-src 'self' data:`)가 막으므로 오류입니다. `web/content/`는 만들어진 폴더이고, 그 안의 `.gitignore`가 폴더 전체를 저장소에서 뺍니다(`web/`의 숨은 파일은 번들에 실리지 않음). `serge-content`는 달라진 파일만 쓰고 더 쓰지 않는 파일은 지웁니다. 자기가 만들지 않은 `web/content/`가 있으면 건드리지 않고 오류를 냅니다.
- **코드 블록**: 언어는 `rust`, `toml`, `sh`, `ts`, `js`, `json`, `sql`, `text`이고 흔한 별명(`rs`, `bash`, `shell`, `typescript`, `javascript`, `txt`)도 됩니다. 언어를 적지 않으면 색 없이 냅니다. 모르는 언어는 오류입니다. 토큰은 `keyword`, `string`, `comment`, `constant`, `type`, `function` 여섯이고 `<span class="serge-kw">`처럼 짧은 클래스로 나갑니다. 색은 테마 역할(`Primary`, `Success`, `Muted`, `Warning`)이고, 그 역할과 `CodeBackground`의 짝을 팔레트의 AA 검사에 더합니다.
- **금지 문구**: `Content::new().forbid("production-ready").build()`처럼 앱이 정한 문구가 파일에 나오면(대소문자와 줄바꿈 무시) 그 줄을 가리키는 오류입니다. 문서가 그 문구를 써야 하면 `allow_claims = ["production-ready"]`로 허용합니다. serge는 문구를 정하지 않습니다. Markdown 밖의 페이지, meta, JSON-LD에 거는 정직성 검사는 아직 없습니다(`05-implementation-plan.md` §5).
- **오류**: 한 번에 모든 파일의 문제를 `content/docs/install.md:4:9` 꼴의 위치, 그 줄, 고치는 법과 함께 보이고 빌드를 멈춥니다.
- **개발**: `hyve dev`는 `content/`의 변경도 보고 다시 빌드하므로 문서의 오류가 바로 나옵니다. `static` 페이지도 `hyve build`가 쓸 HTML 그대로 보이고, 파일을 저장하면 브라우저가 다시 불러옵니다. 오류가 있으면 터미널에 알리고 마지막으로 성공한 페이지를 남깁니다(제안, 2026-12-25, [개발 서버의 페이지](03-adapters-and-pipeline.md#dev-pages)). 링크 검사와 검색 색인은 `hyve build`에만 있습니다.
- **지금 코드 (2026-12-25, 공개 전)**: 위 규칙대로입니다.
  - 컴파일러는 `crates/serge-content`(front matter는 `front.rs`, 본문은 `markdown.rs`, 하이라이팅은 `highlight.rs`)이고, 모델은 `crates/serge-core/src/content.rs`, `Prose`는 `crates/serge-core/src/widgets/content.rs`입니다.
  - 문서 하나(`crates/serge-content/tests/site/`)를 Markdown에서 두 렌더러의 HTML까지 검사합니다. 컴파일한 식은 `crates/serge/tests/support/document.in`, HTML은 `crates/serge/tests/fixtures/prose.html`이고, SSR과 브라우저(새로 만듦, 복제, 하이드레이션)가 같은 바이트를 냅니다.
  - `Prose`의 자식은 데이터라, `Prose`는 다른 위젯과 달리 소스의 자리마다 템플릿을 두지 않습니다. 같은 자리에 다른 문서가 오면 템플릿이 맞지 않기 때문입니다.
  - 문단 밖의 HTML 주석(`<!-- -->`)은 오류가 아니고 페이지에 나가지 않습니다.
  - 앱의 예는 `apps/serge-site`의 `build.rs`, `content/`, `src/lib.rs`의 `Guide`입니다.

### 확정 문법 기준 예시 (컴포넌트 조립 · `ui!` · 인라인 서버 함수 · Shm Ring Buffer · Live Activity)

```rust
use hyve::prelude::*;
use serge::prelude::*;

// 1) 도메인/기능 단위 조립: `serge::feature()` 순수 Rust 체이닝 고정 (`orbic::component()`와 충돌 0)
pub fn project_feature() -> UiFeature {
    feature()
        .provide(|| ProjectDraftStore { title: signal(String::new()), exposure: signal(0.0_f32) })
        .wrap(RequireAuth::redirect("/login"))
        .route("/projects", ProjectEditorCard)
}

// 2) 뷰(UI 트리) 마크업: `ui!` 5대 최소 문법 + 인라인 `#[server]` 호출 (Web DOM & Native GPU/CPU 공통)
#[component]
pub fn ProjectEditorCard(store: Ctx<ProjectDraftStore>) -> Element {
    // 라우트 진입 컴포넌트는 주입(`Ctx<T>`)과 라우트 파라미터만 받는다. `Signal<T>`는 `Copy` 핸들이라 꺼내 써도 된다.
    let exposure = store.exposure;
    let liked = signal(false);

    ui! {
        Card {
            layout: v_stack,
            gap: 8px,
            padding: 12px,
            Text { "Exposure: {exposure():.2}" }
            Slider {
                range: -5.0..=5.0,
                value: exposure(),
                changed(v) => { exposure.set(v); }
            }
            Button {
                text: if liked() { "좋아요 취소" } else { "좋아요" },
                clicked => { liked.toggle(); }
            }
            Button {
                text: "저장",
                clicked => async move {
                    // `#[server]` 함수 호출: 클라이언트 빌드에서는 서버 본문·DB 의존성이 완전히 제거된 RPC 스텁으로 치환됨
                    let _ = create_project_rpc(CreateProject { title: store.title.get() }).await;
                }
            }
            // 저수준 GPU/CPU 또는 Canvas/WebGPU 직접 드로잉이 필요할 때는 Canvas 위젯의 paint 이벤트로 탈출
            Canvas {
                height: 64px,
                paint(bounds, ctx) => {
                    ctx.draw_histogram(bounds, exposure());
                }
            }
        }
    }
}

// 3) 로컬 엔진 공유 메모리 Ring Buffer(`SharedRingBuf`, #[repr(C)] POD) & iOS Dynamic Island(`#[ios::live_activity]`) 활용
#[component]
pub fn RealtimeTelemetry(ring_buf: SharedRingBuf<FrameMetrics>) -> Element {
    ui! {
        Canvas {
            height: 80px,
            paint(bounds, ctx) => {
                // 인프로세스든 로컬 데몬(Shm IPC)이든 찢어짐(tearing) 없는 스냅샷/읽기 가드로 최신 샘플을 안전하게 드로잉
                let mut samples = [FrameMetrics::ZERO; 128];
                let n = ring_buf.read_latest_snapshot(&mut samples);
                ctx.draw_sparkline(bounds, &samples[..n]);
            }
        }
    }
}

// Apple ActivityKit 제약상 런타임 GPU 렌더링이 불가하므로,
// 정적 ui! 서브셋(Canvas·실시간 signal 제외)을 `hyve build` 시점에 SwiftUI Widget Extension으로 트랜스파일(codegen)함
#[ios::live_activity]
pub fn ExportIsland(state: ExportStatus) -> LiveActivity {
    live_activity! {
        compact_leading: ui! { Icon { "cube" } },
        compact_trailing: ui! { Text { "{(state.progress * 100.0) as u32}%" } },
        expanded: ui! {
            Stack { gap: 8px,
                Text { "{state.project_name} 내보내는 중..." }
                ProgressBar { value: state.progress }
            }
        }
    }
}
```

위 예제의 `#[ios::live_activity]`와 `#[android::widget]`는 정적 뷰를 플랫폼 코드로 컴파일합니다. `[package.metadata.serge]`에 `widgets = ["src/platform_widgets.rs"]`와 Android 라이브러리의 `android_package`를 선언하면 `hyve build`가 생성합니다. 결과는 `target/serge-widgets/<패키지>/current`에 기록된 세대 디렉터리에 있습니다. 빌드는 새 세대를 공개한 뒤 현재 세대와 직전 세대(호스트 빌드가 아직 읽고 있을 수 있음)를 남기고, 10분 넘게 바뀌지 않은 옛 세대를 지웁니다(확정, 2026-11-30). iOS 디렉터리는 ActivityAttributes·SwiftUI 화면·WidgetBundle 진입점을 담습니다. Android 디렉터리는 Glance 위젯·수신기·매니페스트·리소스를 담은 Gradle 라이브러리입니다. 호스트는 선언 함수를 호출해 얻은 `PlatformWidget.state_json`을 전달합니다. JSON에는 뷰에서 참조하는 필드만 실립니다. [실행 예제](../apps/serge-playground/src/platform_widgets.rs) · [코드 생성 테스트](../apps/serge-cli/tests/widgets.rs)

**`Icon`의 이름 (제안, 2026-12-02)**: `Icon { "<이름>" }`의 문자열은 선언한 플랫폼의 아이콘 이름입니다. serge는 한 플랫폼의 이름을 다른 플랫폼의 이름으로 바꾸지 않습니다.
- **iOS** (`#[ios::live_activity]`, `#[ios::widget]`): SF Symbol 이름(`"cube"`, `"cube.fill"`)이며 `Image(systemName:)`에 그대로 넘어갑니다. 빌드는 이 이름을 검사하지 않습니다.
- **Android** (`#[android::widget]`): 앱의 drawable 리소스 이름(`res/drawable/<이름>.png`·`.xml`의 `<이름>`)이며 `R.drawable.<이름>`으로 참조합니다. 영문 소문자로 시작하고 소문자 a–z, 숫자 0–9, `_`만 쓰며 Java 예약어(`new`, `class` 등)가 아니어야 합니다. Android의 파일 리소스 이름 규칙(소문자·숫자·`_`, Java 예약어 제외)에서 첫 글자를 영문 소문자로 좁힌 것입니다. 이를 벗어난 이름은 그런 drawable이 있을 수 없으므로, 매크로가 그 문자열을 가리키는 컴파일 오류를 냅니다. `in`, `object`처럼 Kotlin에서만 예약어인 이름은 생성 코드가 백틱으로 감싸 참조합니다(2026-12-02 고침: 전에는 매크로가 `"cube.fill"` 같은 이름을 받아들이고 `hyve build`에서야 위젯 이름을 가리키는 오류가 났으며, `"new"`·`"in"`은 컴파일되지 않는 Kotlin을 만들었습니다).

[Android 리소스 이름 검사](https://android.googlesource.com/platform/tools/base/+/refs/heads/studio-main/sdk-common/src/main/java/com/android/ide/common/resources/FileResourceNameValidator.java) · [Kotlin 예약어의 백틱 참조](https://kotlinlang.org/docs/java-interop.html#escaping-for-java-identifiers-that-are-keywords-in-kotlin) · [`Image(systemName:)`](https://developer.apple.com/documentation/swiftui/image/init(systemname:))

> 위 `ui!` 5대 최소 문법과 `feature()`/`#[component]` 분리는 확정 규격이며, 잔여 타깃 확장 세부 사항은 [`04-open-questions.md`](04-open-questions.md)에서 추적합니다.

## 2. `hyve` CLI와 통합된 멀티타깃 개발 흐름

- **내장 웹 데브 서버 (`serge-web-dev` / `hyve dev --web`)**: CRA(Create React App)나 Vite처럼 `orbic` 백엔드 없이도 즉시 로컬 개발 서버를 띄워 WASM/JS 번들링, 정적 에셋 서빙, SPA 라우팅 폴백, 상태 보존 HMR을 수행합니다.
  - **없는 도구의 설치 (제안, 2026-12-02)**: 웹 빌드에는 Rust 타깃 `wasm32-unknown-unknown`과, `Cargo.lock`의 `wasm-bindgen`과 버전이 같은 `wasm-bindgen` CLI가 필요합니다. `hyve dev`가 없는 도구를 직접 설치한다는 것은 `hyve`의 확정 사항이고(`hyve/docs/04-open-questions.md` #3), 이 둘은 `hyve-serge`가 맡습니다. `hyve`가 단계에 넘기는 환경 변수 둘을 따릅니다. `HYVE_TOOLS`는 `hyve`가 자기 도구를 두는 폴더이고, `HYVE_TOOLS_INSTALL=1`은 없는 도구를 설치해도 된다는 뜻입니다(`hyve/docs/01-dx-and-dsl.md` §2 "없는 도구의 설치").
    - **`wasm-bindgen`**: PATH에 있고 버전이 맞으면 그것을 씁니다. 아니면 `<HYVE_TOOLS>/wasm-bindgen-cli-<버전>/bin/`에 있는 것을 씁니다. 둘 다 아니고 설치해도 되면 `cargo install wasm-bindgen-cli --version =<버전> --locked --root <그 폴더>`를 실행합니다. PATH에 있는 다른 버전은 그대로 둡니다. (제안, 2026-12-05) 이 `cargo install`에는 따로 빌드 폴더(`CARGO_TARGET_DIR=<HYVE_TOOLS>/.build/wasm-bindgen-cli-<버전>`)를 주고, 설치가 끝나면 그 폴더를 지웁니다(`hyve`가 자기 도구를 설치할 때와 같음). 페이지만 빌드하는 단계는 `CARGO_TARGET_DIR=<target>/ui`를 받으므로(`hyve/docs/01-dx-and-dsl.md` §2), 그 값을 물려주면 도구의 릴리스 빌드가 `<target>/ui/release`에 남습니다.
    - **타깃**: 설치해도 될 때만 빌드 전에 확인합니다. `rustc --print target-libdir --target wasm32-unknown-unknown`이 알려 준 폴더가 없으면 워크스페이스 루트에서 `rustup target add wasm32-unknown-unknown`을 실행합니다. 그 워크스페이스가 쓰는 툴체인에 더해집니다. `rustup`이 없으면 설치하지 않고, 빌드가 실패하면 지금처럼 설치 명령을 알립니다.
    - **변수가 없을 때**: `hyve-serge`를 직접 실행하거나 `hyve build`, `hyve dev --no-install`로 부르면 설치하지 않고 설치 명령을 알립니다. `HYVE_TOOLS`만 있으면 그 폴더에 이미 있는 것은 씁니다.
    - **알림과 확인**: 설치하기 전에 무엇을 하는지 한 줄로 알리고 `cargo`와 `rustup`의 출력을 그대로 보여 줍니다. 설치하는 프로그램의 표준 입력은 비어 있습니다. 설치한 뒤 한 번 다시 확인하고, 그래도 맞지 않으면 설치한 폴더를 알리고 오류로 끝냅니다.
  - **Phase 1 프로토타입 (2026-11-25)**: 소스가 바뀌면 다시 빌드하고 페이지를 새로 고칩니다(상태 보존 HMR은 **미완**). 웹 앱은 매니페스트의 `[package.metadata.serge] web = true`로 표시하고, 번들은 `target/serge/<패키지>/`에 생깁니다. 앱의 `web/` 폴더(있으면 `index.html` 포함)를 번들에 복사합니다.
  - **`static` 라우트 (제안, 2026-12-25)**: `static` 라우트가 있는 앱은 개발 빌드도 페이지를 export해 서빙합니다. 어느 앱인지, 무엇을 답하는지는 [개발 서버의 페이지](03-adapters-and-pipeline.md#dev-pages)에 있습니다.
- **네이티브 앱 로컬 실행**. `hyve dev --native`는 데스크톱 앱을 빌드해 창을 엽니다. `hyve-state`를 보존하는 네이티브 핫리로드와 모바일 타깃 선택(`--ios`, `--android`)은 후속 단계의 목표입니다.
- **옵션 없는 `dev`가 띄우는 것 (제안, 2026-12-02)**: `hyve init`이 무엇을 만들지 묻고 고른 것만 쓰게 되었고, 만든 뒤 옵션 없는 `hyve dev`가 고른 것을 띄워야 합니다(`hyve/docs/01-dx-and-dsl.md` §2 "`init`이 묻는다", 사용자가 2026-12-02에 확정). 그 약속 가운데 UI 쪽을 `serge`의 `dev` 단계가 지킵니다. 아래 방식은 제안입니다.
  - 앱의 `[package.metadata.serge]`가 정합니다. `web = true`면 페이지를, `desktop = true`면 데스크톱 창을 띄우고, 둘 다면 둘 다 띄웁니다. `desktop`은 새 키입니다.
  - `desktop`이 없는 앱(0.1.2까지의 템플릿)은 전과 같이 페이지 옆에 창도 띄웁니다. `desktop = false`인 앱은 창을 빌드하지도 않습니다.
  - `--web`과 `--native`는 전과 같이 그것 하나만 띄웁니다. 앱이 그 대상을 갖지 않았다고 적었으면(`web = false`, `desktop = false`) 시도하지 않고, 그 앱에 그것이 없다는 것과 더하는 방법을 알리고 실패합니다(2026-12-02 고침: `desktop = false`인 풀스택 앱에서 `--native`가 서버 실행 파일을 창으로 잘못 골라 "`server` 피처가 필요하다"는 Cargo 오류로 끝났습니다).
  - 앱은 `web = true`이거나 `desktop = true`인 패키지입니다(전에는 `web = true`만). 그런 패키지가 있을 때만 `dev` 단계를 제공하므로, 휴대폰 전용 앱에서 `hyve dev`는 서버만 띄웁니다. 둘 다 아닌 패키지를 `-p`로 지목하면 띄울 것이 없다고 알리고 실패합니다.
- **통합 정적 검증 (`hyve lint`)**: 웹 접근성(a11y)·Hydration 불일치 검사와 네이티브 UI 스레드 블로킹·WebView 무단 유입·레이아웃 순환 참조 검사를 함께 수행합니다.
- **헤드리스 통합 테스트 (`hyve test`)**: 웹 타깃은 헤드리스 DOM/SSR 스냅샷으로, 네이티브 타깃은 **CPU 폴백 렌더러(`serge-native-cpu`)**를 이용한 프레임 버퍼 스냅샷 및 입력 시뮬레이션으로 GPU 없는 CI에서도 고속 검증합니다.

### 개발 세션·데스크톱 실행 기록 (2026-11-26)

`hyve dev --web`과 `hyve dev --native`에서 키와 타입을 지정한 `dev_signal`의 값을 재빌드 뒤 복원합니다. 웹에서는 탭 단위로 보관하고 네이티브에서는 개발 런처가 세션을 관리합니다. 잘못된 빌드를 고치면 마지막 성공한 앱의 값을 이어갑니다. 여러 창에 공유할 값은 `hyve::state::shared_signal`을 사용합니다. 워커가 변경하면 각 창의 UI 스레드가 해당 화면의 구독자를 실행합니다. [실제 재빌드 테스트](../apps/serge-cli/tests/reload.py) · [다중 창 CPU·Metal 테스트](../apps/serge-playground/tests/windows.rs)

`serge/desktop-system`으로 네이티브 메뉴·트레이를 활성화할 수 있습니다. macOS에서는 메뉴 막대, 컨텍스트 메뉴와 상태 항목의 명령이 포커스를 가진 창의 뷰에 전달됩니다. Linux X11 창은 네이티브 GTK 메뉴 막대와 우클릭 메뉴를 열고, 메뉴 명령을 포커스한 창으로 전달합니다. Wayland 세션에서는 XWayland로 GTK 메뉴와 웹뷰를 열 수 있습니다. 순수 Wayland 창은 데스크톱 셸의 D-Bus 상태 항목을 사용합니다. 버튼·체크박스·입력·슬라이더는 AccessKit을 통해 상태와 액션을 노출합니다. [AppKit 명령 테스트](../apps/serge-playground/tests/system_menu.rs) · [접근성 테스트](../crates/serge/tests/native.rs)

### 적응형 웹 탐색과 모달

`serge/ionic` 피처의 `ionic::shell(navigation, content)`는 같은 탐색 요소를 넓은 화면에서는 측면에, 좁은 화면에서는 하단에 배치합니다. `ionic::sheet(label, dismiss_label, content, on_dismiss)`를 조건부 영역에 넣으면 모달 안에서 포커스가 순환하고 닫은 뒤 열었던 컨트롤로 돌아갑니다. Escape, 배경 클릭과 손잡이의 아래쪽 스와이프가 같은 닫기 콜백을 호출합니다. SSR 호스트는 `ionic::STYLESHEET`을 문서 head에 포함할 수 있습니다. [컴포넌트](../crates/serge-web-ionic/src/lib.rs) · [Chrome 인수 테스트](../crates/serge/tests/web.rs)

### Android 앱 실행과 인수

`hyve init`의 UI·풀스택 템플릿은 Android NativeActivity 진입점을 포함합니다. 메인 활동이 제공한 `AndroidApp`을 `serge::android::launch`에 넘기면 같은 라우트와 화면을 실행합니다. 터치와 키보드 포커스는 네이티브 트리를 사용하고 AccessKit이 Android 접근성 트리와 액션을 연결합니다. 앱이 배경으로 가면 렌더 표면을 해제하고 복귀 시 같은 뷰 상태로 다시 그립니다. Vulkan 소프트웨어 어댑터만 제공하는 Android 환경에서는 CPU로 그립니다. [Android NativeActivity](https://developer.android.com/reference/android/app/NativeActivity)

`serge-playground`는 기본적으로 앱의 `127.0.0.1:3000/v1`에 접속합니다. 개발 에뮬레이터에서 호스트 서버를 쓸 때는 `adb reverse tcp:3000 tcp:3000`으로 연결합니다. 다른 주소는 빌드 시 `SERGE_API_URL`로 지정합니다. 인수 테스트는 선택한 에뮬레이터에서만 임시 서버와 포트를 사용해 APK 설치, 카운터 상태 복원, 로그인·프로젝트 입력·저장·재조회, 세션 만료 후 쓰기 거부와 DB 행 수를 확인합니다. Android 35 arm64에서 APK와 AAB로부터 생성한 APK 양쪽에서 수행했습니다. [에뮬레이터 통합 테스트](../apps/serge-playground/tests/android/projects.py)
