import {
  BarChart3,
  BookOpen,
  CreditCard,
  Factory,
  FileCheck2,
  FilePlus2,
  FileSpreadsheet,
  History,
  LayoutGrid,
  Package,
  PencilLine,
  ReceiptText,
  Settings,
  ShieldCheck,
  ShoppingBag,
  Users,
} from 'lucide-react';
import type { LucideIcon } from 'lucide-react';

export interface SubPageDef {
  id: string;
  label: string;
  path: string;
  badge?: string;
  icon?: LucideIcon;
}

export interface AppDef {
  id: string;
  label: string;
  path: string;
  icon: LucideIcon;
  subpages: SubPageDef[];
}

export const APPS: AppDef[] = [
  {
    id: 'billing',
    label: 'Billing',
    path: '/billing/dashboard',
    icon: ReceiptText,
    subpages: [
      { id: 'dashboard', label: 'Dashboard', path: '/billing/dashboard', icon: LayoutGrid },
      { id: 'ledger', label: 'Ledger', path: '/billing/ledger', icon: BookOpen },
      { id: 'new-bill', label: 'New Bill', path: '/billing/new-bill', icon: FilePlus2 },
      { id: 'estimates', label: 'Estimates', path: '/billing/estimates', icon: FileSpreadsheet },
      { id: 'orders', label: 'Orders & Manifests', path: '/billing/orders', icon: ShoppingBag },
      { id: 'payments', label: 'Payments & Credit Notes', path: '/billing/payments', icon: CreditCard },
      { id: 'edit', label: 'Edit Bills & Payments', path: '/billing/edit', icon: PencilLine },
      { id: 'history', label: 'History', path: '/billing/history', icon: History },
    ],
  },
  {
    id: 'contacts',
    label: 'Contacts',
    path: '/contacts',
    icon: Users,
    subpages: [
      { id: 'all', label: 'All Customers', path: '/contacts' },
      { id: 'suppliers', label: 'Suppliers', path: '/contacts/suppliers' },
      { id: 'tracking', label: 'Portal Read Receipts', path: '/contacts/tracking' },
    ],
  },
  {
    id: 'products',
    label: 'Products',
    path: '/products',
    icon: Package,
    subpages: [
      { id: 'catalog', label: 'Catalog', path: '/products' },
      { id: 'categories', label: 'Categories', path: '/products/categories' },
      { id: 'inventory', label: 'Batches & Inventory', path: '/products/inventory' },
    ],
  },
  {
    id: 'manufacturing',
    label: 'Manufacturing',
    path: '/manufacturing',
    icon: Factory,
    subpages: [
      { id: 'bmr', label: 'BMR Pipeline', path: '/manufacturing' },
      { id: 'formulas', label: 'Master Formulas', path: '/manufacturing/formulas' },
      { id: 'materials', label: 'Raw Materials', path: '/manufacturing/materials' },
      { id: 'procurement', label: 'Suppliers & POs', path: '/manufacturing/procurement' },
    ],
  },
  {
    id: 'compliance',
    label: 'Compliance',
    path: '/compliance',
    icon: ShieldCheck,
    subpages: [
      { id: 'licenses', label: 'Licenses & Deadlines', path: '/compliance' },
      { id: 'vault', label: 'Document Vault', path: '/compliance/vault', icon: FileCheck2 },
      { id: 'staff', label: 'Staff Directory', path: '/compliance/staff' },
    ],
  },
  {
    id: 'analytics',
    label: 'Analytics',
    path: '/analytics',
    icon: BarChart3,
    subpages: [
      { id: 'overview', label: 'Sales Overview', path: '/analytics' },
      { id: 'aging', label: 'Customer Aging', path: '/analytics/aging' },
      { id: 'reports', label: 'GST & Ayush Reports', path: '/analytics/reports' },
    ],
  },
  {
    id: 'settings',
    label: 'Settings',
    path: '/settings/billing',
    icon: Settings,
    subpages: [
      { id: 'workspace', label: 'Workspace & Fiscal Year', path: '/settings/workspace' },
      { id: 'appearance', label: 'Appearance & Themes', path: '/settings/appearance' },
      { id: 'billing', label: 'Billing & Invoices', path: '/settings/billing' },
      { id: 'email', label: 'Email Reminders', path: '/settings/email' },
      { id: 'profile', label: 'Profile & Security', path: '/settings/profile' },
      { id: 'workers', label: 'Team & Access', path: '/settings/workers' },
      { id: 'storage', label: 'Database & Backups', path: '/settings/storage' },
      { id: 'android', label: 'Android Releases', path: '/settings/android' },
    ],
  },
];

export const QUICK_CREATE_ITEMS = [
  { label: 'New Invoice / Bill', path: '/billing/new-bill', hint: 'Tax invoice' },
  { label: 'Record Payment', path: '/billing/payments', hint: 'Cash, UPI, Bank' },
  { label: 'New Estimate', path: '/billing/estimates', hint: 'Quotation' },
  { label: 'New Sales Order', path: '/billing/orders', hint: '3-stage workflow' },
  { label: 'New Customer', path: '/contacts', hint: 'CRM record' },
  { label: 'New Product', path: '/products', hint: 'Catalog SKU' },
];
