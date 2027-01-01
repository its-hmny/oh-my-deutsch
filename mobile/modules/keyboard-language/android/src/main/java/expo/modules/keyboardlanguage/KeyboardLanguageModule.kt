package expo.modules.keyboardlanguage

import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition

class KeyboardLanguageModule : Module() {
  override fun definition() = ModuleDefinition {
    Name("KeyboardLanguage")

    View(KeyboardLanguageView::class) {
      Prop("language") { view: KeyboardLanguageView, language: String? ->
        view.setLanguage(language)
      }
    }
  }
}
