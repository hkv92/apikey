const vnNumber = new Intl.NumberFormat("vi-VN");
const vnMoney = new Intl.NumberFormat("vi-VN", { maximumFractionDigits: 0 });
const vnMoneySmall = new Intl.NumberFormat("vi-VN", {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});

export function money(v: number): string {
  return `${vnMoney.format(v)} ₫`;
}

/** Giá một request: từ 1 ₫ trở lên làm tròn, nhỏ hơn thì giữ 2 số lẻ. */
export function cost(v: number): string {
  return `${(v >= 1 ? vnMoney : vnMoneySmall).format(v)} ₫`;
}

export function tokens(v: number): string {
  return vnNumber.format(v);
}
