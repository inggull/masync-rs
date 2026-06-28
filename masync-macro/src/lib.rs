// Copyright 2025 Junseop Weon

// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at

//     http://www.apache.org/licenses/LICENSE-2.0

// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

extern crate proc_macro;

#[proc_macro_attribute]
pub fn main(_attr: proc_macro::TokenStream, item: proc_macro::TokenStream) -> proc_macro::TokenStream {
    // 입력된 함수를 구문 분석한다
    let input_fn = syn::parse_macro_input!(item as syn::ItemFn);
    let fn_asyncness = &input_fn.sig.asyncness;
    let fn_name = &input_fn.sig.ident;
    let fn_return_type = &input_fn.sig.output;
    let fn_block = &input_fn.block;
    // 반환할 함수를 생성한다
    let mut return_stream = quote::quote! {
        fn #fn_name() #fn_return_type {
            let mut executor = masync::Executor::new();
            executor.block_on(async_main())
        }

        #fn_asyncness fn async_main() #fn_return_type {
            #fn_block
        }
    };
    // `main` 함수 정의에서 `async` 키워드 사용을 강제한다
    if fn_asyncness.is_none() {
        let msg = "this function is not asynchronous";
        return_stream.extend(syn::Error::new_spanned(input_fn.sig.fn_token, msg).into_compile_error());
    }
    return_stream.into()
}