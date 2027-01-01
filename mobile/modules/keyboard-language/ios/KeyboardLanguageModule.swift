import ExpoModulesCore

public class KeyboardLanguageModule: Module {
  public func definition() -> ModuleDefinition {
    Name("KeyboardLanguage")

    View(KeyboardLanguageView.self) {
      Prop("language") { (view: KeyboardLanguageView, language: String?) in
        view.language = language
      }
    }
  }
}
