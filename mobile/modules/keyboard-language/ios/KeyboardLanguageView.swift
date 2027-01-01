import ExpoModulesCore
import ObjectiveC
import UIKit

/**
 Wraps answer fields and asks the keyboard for their language. UIKit asks a responder's
 `textInputMode` which keyboard to show, and picks among the keyboards the user has enabled.
 React Native's text fields (`RCTUITextField`, `RCTUITextView`) don't override it, so the first
 time a field of such a class is wrapped, its class gets an override with `class_addMethod`:
 it returns the enabled keyboard whose language matches the one set on the field, and for every
 other field of that class, UIResponder's answer as before.

 `class_addMethod` adds the method only where the class has none of its own. Nothing is
 exchanged: if React Native ever overrides `textInputMode` itself, its version stays and this
 does nothing.
 */
final class KeyboardLanguageView: ExpoView {
  var language: String? {
    didSet { apply(to: self) }
  }

  override func didAddSubview(_ subview: UIView) {
    super.didAddSubview(subview)
    apply(to: subview)
  }

  private func apply(to view: UIView) {
    if view is UITextField || view is UITextView {
      KeyboardLanguage.set(language, on: view)
      return
    }
    view.subviews.forEach { apply(to: $0) }
  }
}

enum KeyboardLanguage {
  nonisolated(unsafe) private static var languageKey: UInt8 = 0
  nonisolated(unsafe) private static var patched = Set<ObjectIdentifier>()

  /** Sets the language `field` asks for, `nil` for the usual keyboard. */
  static func set(_ language: String?, on field: UIView) {
    guard let responder = field as? UIResponder else { return }
    addOverride(to: type(of: responder))
    let old = objc_getAssociatedObject(responder, &languageKey) as? String
    guard old != language else { return }
    objc_setAssociatedObject(responder, &languageKey, language, .OBJC_ASSOCIATION_COPY_NONATOMIC)
    // A focused field shows the new keyboard at once.
    if responder.isFirstResponder {
      responder.reloadInputViews()
    }
  }

  /** The enabled keyboard for `responder`'s language, if it has one and it's enabled. */
  fileprivate static func mode(for responder: UIResponder) -> UITextInputMode? {
    guard let language = objc_getAssociatedObject(responder, &languageKey) as? String else {
      return nil
    }
    return UITextInputMode.activeInputModes.first { mode in
      guard let primary = mode.primaryLanguage else { return false }
      return primary == language || primary.hasPrefix("\(language)-")
    }
  }

  private static func addOverride(to cls: AnyClass) {
    let id = ObjectIdentifier(cls)
    guard !patched.contains(id) else { return }
    patched.insert(id)

    let selector = #selector(getter: UIResponder.textInputMode)
    guard let inherited = class_getInstanceMethod(cls, selector),
      let superclass = class_getSuperclass(cls)
    else { return }
    // What the superclass answers, for fields without a language.
    let fallback = class_getMethodImplementation(superclass, selector)
    typealias Getter = @convention(c) (AnyObject, Selector) -> UITextInputMode?
    let original = unsafeBitCast(fallback, to: Getter.self)

    let block: @convention(block) (UIResponder) -> UITextInputMode? = { responder in
      mode(for: responder) ?? original(responder, selector)
    }
    // Adds the method only if `cls` doesn't implement it itself.
    class_addMethod(
      cls, selector, imp_implementationWithBlock(block), method_getTypeEncoding(inherited))
  }
}
