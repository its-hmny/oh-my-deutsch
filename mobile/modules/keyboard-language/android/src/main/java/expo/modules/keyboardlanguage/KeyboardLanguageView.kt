package expo.modules.keyboardlanguage

import android.content.Context
import android.os.LocaleList
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import expo.modules.kotlin.AppContext
import expo.modules.kotlin.views.ExpoView

/**
 * Wraps answer fields and asks the keyboard for their language: every EditText inside gets it as
 * its IME hint locale, which Gboard follows when that language is enabled in it. A field that's
 * already focused gets its keyboard restarted, so the change shows at once.
 */
class KeyboardLanguageView(context: Context, appContext: AppContext) :
  ExpoView(context, appContext) {
  private var locales: LocaleList? = null

  fun setLanguage(language: String?) {
    locales = language?.takeIf { it.isNotBlank() }?.let { LocaleList.forLanguageTags(it) }
    apply(this)
  }

  // React Native measures and lays out the fields inside, as it does a View's children.
  // ExpoView is a LinearLayout, whose own passes (on focus, or while typing) would measure them
  // again at their content's size and squeeze them to it. Like React Native's ReactViewGroup,
  // take the size given and leave the children as they are.
  override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
    setMeasuredDimension(
      MeasureSpec.getSize(widthMeasureSpec),
      MeasureSpec.getSize(heightMeasureSpec),
    )
  }

  override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) = Unit

  override fun onViewAdded(child: View) {
    super.onViewAdded(child)
    apply(child)
  }

  private fun apply(view: View) {
    when (view) {
      is EditText -> hint(view)
      is ViewGroup -> for (index in 0 until view.childCount) apply(view.getChildAt(index))
    }
  }

  private fun hint(field: EditText) {
    if (field.imeHintLocales == locales) return
    field.imeHintLocales = locales
    if (field.isFocused) {
      context.getSystemService(InputMethodManager::class.java)?.restartInput(field)
    }
  }
}
